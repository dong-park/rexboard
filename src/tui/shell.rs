//! ui.toml's commands: what they are told of the selected row, and running them in the board's
//! terminal or behind it.

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};

use ratatui::DefaultTerminal;
use ratatui::crossterm::{cursor, execute, terminal as term};

use super::keys::Command;
use crate::board::Row;
use crate::rex;

/// A command and the row it runs on.
#[derive(Debug, PartialEq)]
pub struct Shell {
    /// What the footer calls it.
    pub name: String,
    command: String,
    pub background: bool,
    env: Vec<(String, String)>,
    /// The pane's foreground process, when it is on this machine: its directory is the command's.
    pid: Option<u32>,
}

impl Shell {
    /// The row reaches the command only in its environment, never in the command's text.
    pub fn new(command: &Command, row: Option<&Row>) -> Shell {
        let mut env = Vec::new();
        if let Some(row) = row {
            let p = &row.pane;
            let own = [
                ("KEY", row.key.as_str()),
                ("HOST", &p.host),
                ("SESSION_ID", &p.session_id),
                ("SESSION", &p.session),
                ("TAB", &p.tab),
                ("BLOCK", &p.block_id),
                ("PANE", &p.pane),
                ("TITLE", &p.title),
                ("AGENT", p.harness.as_deref().unwrap_or_default()),
                ("STATE", &p.state),
                ("MSG", p.msg.as_deref().unwrap_or_default()),
            ];
            // An environment value cannot hold a NUL.
            env = own
                .map(|(name, value)| (format!("REXBOARD_ROW_{name}"), value.replace('\0', "")))
                .into();
        }
        Shell {
            name: command
                .description
                .clone()
                .unwrap_or_else(|| command.command.clone()),
            command: command.command.clone(),
            background: command.background,
            env,
            pid: row
                .filter(|row| row.pane.host == "local")
                .and_then(|row| row.pane.pid),
        }
    }

    /// A login shell, so a board started from Rex, whose PATH is short, finds what a terminal does.
    fn process(&self) -> Process {
        let mut process = Process::new("/bin/sh");
        process.args(["-lc", &self.command]);
        process.envs(self.env.iter().map(|(name, value)| (name, value)));
        if let Some(dir) = self.pid.and_then(directory) {
            process.env("REXBOARD_ROW_CWD", &dir).current_dir(dir);
        }
        process
    }

    fn failed(&self, status: std::process::ExitStatus) -> Result<(), String> {
        if status.success() {
            Ok(())
        } else {
            Err(format!("{} failed: {status}", self.name))
        }
    }
}

/// The directory process `pid` is in.
fn directory(pid: u32) -> Option<PathBuf> {
    if let Ok(dir) = std::fs::read_link(format!("/proc/{pid}/cwd")) {
        return Some(dir);
    }
    let out = Process::new("lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let dir = PathBuf::from(text.lines().find_map(|line| line.strip_prefix('n'))?);
    dir.is_dir().then_some(dir)
}

/// Runs it behind the board and waits; its output goes nowhere.
pub fn behind(shell: &Shell) -> Result<(), String> {
    let mut process = shell.process();
    process
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Its own group, so a ctrl-c in the terminal is not for it.
        .process_group(0);
    let status = rex::spawn(&mut process)
        .and_then(|mut child| child.wait())
        .map_err(|err| format!("{} failed: {err}", shell.name))?;
    shell.failed(status)
}

/// Gives it the board's terminal until it exits, then takes the terminal back.
pub fn in_terminal(shell: &Shell, terminal: &mut DefaultTerminal) -> Result<(), String> {
    let mut process = shell.process();
    // The board ignores ctrl-c meanwhile, and the command must not inherit that.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        process.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
    }
    let _ = term::disable_raw_mode();
    let _ = execute!(std::io::stdout(), term::LeaveAlternateScreen, cursor::Show);
    let ran = rex::spawn(&mut process).and_then(|mut child| child.wait());
    let back = term::enable_raw_mode()
        .and_then(|()| execute!(std::io::stdout(), term::EnterAlternateScreen))
        .and_then(|()| terminal.clear());
    crate::stop_on_signals();
    back.map_err(|err| format!("the terminal did not come back: {err}"))?;
    let status = ran.map_err(|err| format!("{} failed: {err}", shell.name))?;
    shell.failed(status)
}
