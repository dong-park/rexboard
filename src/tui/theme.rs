//! The board's one style system: semantic roles for every piece of text, the marks it draws, and
//! a table of how each row state looks. Nothing outside this file picks a colour or a glyph, so a
//! new look is an edit here.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{DateTime, Utc};
use ratatui::style::{Color, Modifier, Style};

use crate::board::{Group, Row};

/// The colours every role draws with. The default is ANSI named colours only, so the terminal's
/// own theme carries through; ui.toml's `[theme]` picks another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    /// Plain text; None is the terminal's own.
    pub text: Option<Color>,
    /// Text that steps back; None dims the plain text.
    pub muted: Option<Color>,
    pub accent: Color,
    pub red: Color,
    pub green: Color,
    pub yellow: Color,
    pub selection_bg: Color,
    /// Behind the whole board; None is the terminal's own.
    pub panel_bg: Option<Color>,
}

impl Palette {
    pub const TERMINAL: Palette = Palette {
        text: None,
        muted: None,
        accent: Color::Cyan,
        red: Color::Red,
        green: Color::Green,
        yellow: Color::Yellow,
        selection_bg: Color::DarkGray,
        panel_bg: None,
    };

    /// From 0xRRGGBB: text, muted, accent, red, green, yellow, selection_bg, panel_bg.
    const fn of(c: [u32; 8]) -> Palette {
        const fn rgb(c: u32) -> Color {
            Color::Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
        }
        Palette {
            text: Some(rgb(c[0])),
            muted: Some(rgb(c[1])),
            accent: rgb(c[2]),
            red: rgb(c[3]),
            green: rgb(c[4]),
            yellow: rgb(c[5]),
            selection_bg: rgb(c[6]),
            panel_bg: Some(rgb(c[7])),
        }
    }
}

/// The built-in themes, by the name ui.toml's `[theme] name` takes.
pub const THEMES: [(&str, Palette); 9] = [
    ("terminal", Palette::TERMINAL),
    (
        "catppuccin",
        Palette::of([
            0xcdd6f4, 0x7f849c, 0x89b4fa, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x313244, 0x1e1e2e,
        ]),
    ),
    (
        "catppuccin-latte",
        Palette::of([
            0x4c4f69, 0x7c7f93, 0x1e66f5, 0xd20f39, 0x40a02b, 0xb56a00, 0xccd0da, 0xeff1f5,
        ]),
    ),
    (
        "tokyo-night",
        Palette::of([
            0xc0caf5, 0x737aa2, 0x7aa2f7, 0xf7768e, 0x9ece6a, 0xe0af68, 0x292e42, 0x1a1b26,
        ]),
    ),
    (
        "gruvbox",
        Palette::of([
            0xebdbb2, 0x928374, 0x83a598, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x3c3836, 0x282828,
        ]),
    ),
    (
        "gruvbox-light",
        Palette::of([
            0x3c3836, 0x7c6f64, 0x076678, 0x9d0006, 0x79740e, 0xb57614, 0xebdbb2, 0xfbf1c7,
        ]),
    ),
    (
        "nord",
        Palette::of([
            0xd8dee9, 0x7b88a1, 0x88c0d0, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x3b4252, 0x2e3440,
        ]),
    ),
    (
        "dracula",
        Palette::of([
            0xf8f8f2, 0x8090c0, 0xbd93f9, 0xff5555, 0x50fa7b, 0xf1fa8c, 0x44475a, 0x282a36,
        ]),
    ),
    (
        "one-dark",
        Palette::of([
            0xabb2bf, 0x7f848e, 0x61afef, 0xe06c75, 0x98c379, 0xe5c07b, 0x3e4451, 0x282c34,
        ]),
    ),
];

thread_local! {
    // Only the thread that draws reads it.
    static PALETTE: Cell<Palette> = const { Cell::new(Palette::TERMINAL) };
}

pub fn set_palette(palette: Palette) {
    PALETTE.set(palette);
}

fn palette() -> Palette {
    PALETTE.get()
}

/// `#RGB`, `#RRGGBB`, an ANSI name, or `reset` for the terminal's own colour.
pub fn colour(text: &str) -> Option<Color> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(hex, 16).ok()?;
        return match hex.len() {
            3 => {
                let part = |shift: u32| ((n >> shift & 15) * 17) as u8;
                Some(Color::Rgb(part(8), part(4), part(0)))
            }
            6 => Some(Color::Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)),
            _ => None,
        };
    }
    match text.as_str() {
        "reset" | "default" | "none" | "transparent" => Some(Color::Reset),
        // An index (`12`) is no name.
        _ if text.bytes().all(|b| b.is_ascii_digit()) => None,
        _ => text.parse().ok(),
    }
}

/// What lies under the whole board: the theme's text colour and background.
pub fn base() -> Style {
    let palette = palette();
    Style {
        fg: palette.text,
        bg: palette.panel_bg,
        ..Style::new()
    }
}

/// `base` with what ui.toml sets for a token.
pub fn over(base: Style, fg: Option<Color>, bold: Option<bool>, dim: Option<bool>) -> Style {
    let mut style = base;
    // A colour of its own replaces the step back too, unless `dim` asks for it.
    if fg.is_some() {
        style = style.remove_modifier(Modifier::DIM);
    }
    match dim {
        Some(true) => style = style.patch(quiet()),
        Some(false) => {
            style = style.remove_modifier(Modifier::DIM);
            if style.fg == palette().muted {
                style.fg = None;
            }
        }
        None => {}
    }
    if let Some(fg) = fg {
        style = style.fg(fg);
    }
    match bold {
        Some(true) => style.add_modifier(Modifier::BOLD),
        Some(false) => style.remove_modifier(Modifier::BOLD),
        None => style,
    }
}

/// The card's and the full view's bar, and the answer bar.
pub const RULE: &str = "━";
/// Each end of a bar.
pub const BAR_END: &str = "━━";
/// After a group header's title.
pub const GROUP_FILL: &str = "┄";
pub const FOLDED: &str = "▸ ";
/// Before the count of rows below the list, or below the card's text.
pub const MORE: &str = "↓";
/// Before the count of the card's lines scrolled off its top.
pub const ABOVE: &str = "↑";
/// The end of a prompt's text.
pub const CURSOR: &str = "▏";
/// Before answer mode's reply line.
pub const PROMPT: &str = "›";
/// The end of a pane line cut at the edge.
pub const CUT: &str = "…";
/// Before each line of a pane's tail in the card.
pub const GUTTER: &str = " │ ";
pub const SORT_UP: char = '↑';
pub const SORT_DOWN: char = '↓';

/// Text as it is: a message's body, a plain row.
pub fn plain() -> Style {
    Style::new()
}

/// Text that steps back: labels, hints, separators, and quiet rows.
pub fn quiet() -> Style {
    match palette().muted {
        Some(muted) => Style::new().fg(muted),
        None => Style::new().add_modifier(Modifier::DIM),
    }
}

/// Text that matters: a headline, a prompt, a key.
pub fn strong() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// The board's name, the key table's title, and an answer armed to send.
pub fn accent() -> Style {
    Style::new()
        .fg(palette().accent)
        .add_modifier(Modifier::BOLD)
}

/// A marked row: its `*` and its location cells. The look of `accent`, for "this one matters to you".
pub fn marked() -> Style {
    accent()
}

/// Something wrong: a failed jump or read, a host down, an extension failing, answer mode.
pub fn alert() -> Style {
    Style::new().fg(palette().red)
}

/// A context window filling up: from 70% warn, from 85% alert; below, nothing to say.
pub fn fill(pct: u8) -> Option<Style> {
    match pct {
        85.. => Some(alert()),
        70.. => Some(Style::new().fg(palette().yellow)),
        _ => None,
    }
}

/// A passing message, or a jump or an answer on its way.
pub fn note() -> Style {
    Style::new().fg(palette().accent)
}

/// The column header and the group headers.
pub fn header() -> Style {
    quiet().add_modifier(Modifier::BOLD)
}

/// A sort or status letter in `base` text.
pub fn letter(base: Style) -> Style {
    base.add_modifier(Modifier::UNDERLINED)
}

/// The selected row or group header.
pub fn selected(base: Style) -> Style {
    base.bg(palette().selection_bg)
}

/// The mark at a cut pane line, on the band `bg` the line was drawn on, if any.
pub fn cut_mark(bg: Option<Color>) -> Style {
    bg.map_or_else(quiet, |bg| quiet().bg(bg))
}

/// The row's name and state on a bar: its state's colour, bold.
pub fn bar_label(row: &Row) -> Style {
    state(row).add_modifier(Modifier::BOLD)
}

/// The answer bar's label.
pub fn alert_label() -> Style {
    alert().add_modifier(Modifier::BOLD)
}

/// How a row looks, before the table says what that means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// Blocked on a permission, or on anything but a question.
    Blocked,
    Question,
    Error,
    /// Done and not yet seen.
    Unseen,
    Seen,
    Working,
    Idle,
    /// A `working` record the board doubts.
    Suspect,
    /// No state, or one only inferred from the pane.
    Unknown,
    /// Its host stopped answering.
    Stale,
}

#[cfg(test)]
pub const LOOKS: [Look; 10] = [
    Look::Blocked,
    Look::Question,
    Look::Error,
    Look::Unseen,
    Look::Seen,
    Look::Working,
    Look::Idle,
    Look::Suspect,
    Look::Unknown,
    Look::Stale,
];

/// What a look draws: the frames it cycles through every `interval` (one, for most), the glyph
/// it holds still when motion is off, and its colour and modifiers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Face {
    pub frames: &'static [&'static str],
    pub interval: Duration,
    pub still: &'static str,
    pub fg: Option<Color>,
    pub modifier: Modifier,
}

impl Face {
    const fn of(glyph: &'static str, fg: Option<Color>, modifier: Modifier) -> Face {
        Face {
            frames: &[],
            interval: Duration::ZERO,
            still: glyph,
            fg,
            modifier,
        }
    }

    pub fn animated(&self) -> bool {
        self.frames.len() > 1 && !self.interval.is_zero()
    }

    /// The frame showing at `now`: from the clock, so every redraw in one interval draws the same.
    pub fn frame(&self, now: DateTime<Utc>, moving: bool) -> &'static str {
        if !moving || !self.animated() {
            return self.still;
        }
        let step = now.timestamp_millis().max(0) as u128 / self.interval.as_millis();
        self.frames[(step % self.frames.len() as u128) as usize]
    }
}

/// The table: how each look is drawn. Each glyph is one cell wide in every terminal and never
/// an emoji, and its shape says the state without the colour.
pub fn face(look: Look) -> Face {
    let loud = Modifier::BOLD;
    let Palette {
        red, green, yellow, ..
    } = palette();
    match look {
        Look::Blocked => Face::of("!", Some(red), loud),
        Look::Question => Face::of("?", Some(red), loud),
        Look::Error => Face::of("✗", Some(red), loud),
        Look::Unseen => Face::of("✓", Some(green), loud),
        Look::Seen => Face::of("✓", None, Modifier::DIM),
        Look::Working => Face {
            frames: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
            interval: Duration::from_millis(160),
            ..Face::of("⠿", Some(yellow), Modifier::empty())
        },
        Look::Idle | Look::Suspect => Face::of("○", None, Modifier::DIM),
        Look::Unknown => Face::of("·", None, Modifier::DIM),
        Look::Stale => Face::of("◌", None, Modifier::DIM),
    }
}

pub fn look(row: &Row) -> Look {
    if row.stale {
        return Look::Stale;
    }
    if row.suspect {
        return Look::Suspect;
    }
    if row.pane.source == "inferred" {
        return Look::Unknown;
    }
    match row.pane.state.as_str() {
        "blocked" if row.pane.kind.as_deref() == Some("question") => Look::Question,
        "blocked" => Look::Blocked,
        "error" => Look::Error,
        "done" if row.seen => Look::Seen,
        "done" => Look::Unseen,
        "working" => Look::Working,
        "idle" => Look::Idle,
        _ => Look::Unknown,
    }
}

static MOTION: AtomicBool = AtomicBool::new(true);

/// Off holds every animated glyph still: tui.json's `"motion": "reduced"` or
/// REXBOARD_REDUCED_MOTION=1.
pub fn set_motion(on: bool) {
    MOTION.store(on, Ordering::Relaxed);
}

pub fn motion() -> bool {
    MOTION.load(Ordering::Relaxed)
}

/// The glyph for a row at `now`.
pub fn glyph(row: &Row, now: DateTime<Utc>) -> &'static str {
    face(look(row)).frame(now, motion())
}

pub fn state(row: &Row) -> Style {
    let face = face(look(row));
    if face.fg.is_none() && face.modifier == Modifier::DIM {
        return quiet();
    }
    Style {
        fg: face.fg,
        ..Style::new().add_modifier(face.modifier)
    }
}

/// How often the board must redraw for these looks to move: the shortest interval of the
/// animated ones, or None when none is or motion is off.
pub fn redraw_every(looks: impl IntoIterator<Item = Look>, moving: bool) -> Option<Duration> {
    looks
        .into_iter()
        .map(face)
        .filter(|face| moving && face.animated())
        .map(|face| face.interval)
        .min()
}

pub fn group_title(group: Group) -> &'static str {
    match group {
        Group::NeedsYou => "NEEDS YOU",
        Group::Working => "WORKING",
        Group::Quiet => "QUIET",
        Group::Unreported => "UNREPORTED",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(millis).unwrap()
    }

    /// Every colour, style and drawn mark comes from here. vt.rs is exempt: it turns the pane's
    /// own colours into styles. Pane text the board reads (`'━'` in screen.rs) is a char, not a
    /// string, so it does not count.
    #[test]
    fn nothing_outside_the_theme_picks_a_colour_or_a_glyph() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tui");
        let picks = [
            "Color::",
            "Style::new()",
            "\"◉",
            "\"✖",
            "\"●",
            "\"◐",
            "\"○",
            "\"·\"",
            "\"✓",
            "\"✗",
            "\"◌",
            "\"⠋",
            "\"⠿",
            "\"━",
            "\"─",
            "\"┄",
            "\"▸",
            "\"▏",
            "\"↓",
            "\"↑",
            "'↑'",
            "'↓'",
            "\" │ ",
            "\" › ",
        ];
        let mut seen = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || ["theme.rs", "icons.rs", "vt.rs"].contains(&name.as_str())
            {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("//") {
                    continue;
                }
                for pick in picks.iter().filter(|p| line.contains(**p)) {
                    seen.push(format!("{name}:{}: {pick}", n + 1));
                }
                // A Nerd Font glyph, written out or escaped, belongs in icons.rs.
                let private = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c) || c >= '\u{f0000}';
                if line.chars().any(private) || line.contains("\\u{e") || line.contains("\\u{f") {
                    seen.push(format!("{name}:{}: a private-use glyph", n + 1));
                }
            }
        }
        assert!(seen.is_empty(), "picked outside the theme: {seen:#?}");
    }

    #[test]
    fn only_working_moves_and_motion_off_holds_it_still() {
        for look in LOOKS {
            let face = face(look);
            assert_eq!(face.animated(), look == Look::Working, "{look:?}");
        }
        let working = face(Look::Working);
        assert_eq!(working.frame(at(0), true), "⠋");
        assert_eq!(working.frame(at(159), true), "⠋");
        assert_eq!(working.frame(at(160), true), "⠙", "one step every 160 ms");
        assert_eq!(
            working.frame(at(1600), true),
            "⠋",
            "ten frames, then round again"
        );
        assert_eq!(working.frame(at(160), false), "⠿", "reduced motion");
        assert_eq!(redraw_every(LOOKS, true), Some(Duration::from_millis(160)));
        assert_eq!(redraw_every(LOOKS, false), None, "reduced motion");
        let resting = LOOKS.into_iter().filter(|look| *look != Look::Working);
        assert_eq!(redraw_every(resting, true), None, "nothing working");
    }

    #[test]
    fn every_state_has_its_glyph() {
        use crate::tui::app::testkit::row;
        let glyph_of = |row: &Row| face(look(row)).frame(at(0), false);
        let mut question = row("a/q", "blocked", "needs_you", false);
        question.pane.kind = Some("question".into());
        let mut permission = row("a/p", "blocked", "needs_you", false);
        permission.pane.kind = Some("permission".into());
        let mut inferred = row("a/i", "working", "unreported", false);
        inferred.pane.source = "inferred".into();
        let mut suspect = row("a/s", "working", "unreported", false);
        suspect.suspect = true;
        let mut stale = row("a/t", "blocked", "unreported", false);
        stale.stale = true;
        let cases = [
            (permission, "!"),
            (row("a/b", "blocked", "needs_you", false), "!"),
            (question, "?"),
            (row("a/e", "error", "needs_you", false), "✗"),
            (row("a/d", "done", "needs_you", false), "✓"),
            (row("a/f", "done", "quiet", true), "✓"),
            (row("a/w", "working", "working", false), "⠿"),
            (row("a/z", "idle", "quiet", false), "○"),
            (suspect, "○"),
            (inferred, "·"),
            (row("a/u", "unknown", "unreported", false), "·"),
            (stale, "◌"),
        ];
        for (row, want) in &cases {
            assert_eq!(glyph_of(row), *want, "{}", row.key);
        }
        let unseen = state(&cases[4].0);
        let seen = state(&cases[5].0);
        assert_eq!(unseen.fg, Some(Color::Green), "done and not seen is green");
        assert!(unseen.add_modifier.contains(Modifier::BOLD));
        assert_eq!(seen.fg, None, "seen fades");
        assert!(seen.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn an_animated_face_steps_by_the_clock_and_sets_the_redraw() {
        let spinner = Face {
            frames: &["a", "b", "c"],
            interval: Duration::from_millis(100),
            ..Face::of("s", None, Modifier::empty())
        };
        assert!(spinner.animated());
        assert_eq!(
            spinner.frame(at(1_000), true),
            "b",
            "1000 / 100 = 10, 10 % 3 = 1"
        );
        assert_eq!(
            spinner.frame(at(1_099), true),
            "b",
            "the same frame for the whole interval"
        );
        assert_eq!(spinner.frame(at(1_100), true), "c");
        assert_eq!(spinner.frame(at(1_200), true), "a", "and round again");
        let one = Face {
            frames: &["x"],
            interval: Duration::from_millis(100),
            ..Face::of("x", None, Modifier::empty())
        };
        assert!(!one.animated(), "one frame never needs a redraw");
    }
}
