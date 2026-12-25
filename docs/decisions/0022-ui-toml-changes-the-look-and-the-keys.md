# 22. ui.toml changes the look and the keys

**Status:** Accepted, 2026-12-25

## Context

[15](0015-scope-and-non-goals.md) kept themes and layouts out of scope, so the board's look changed only by editing its source. The user of this fork wants to shape the board as herdr's sidebar can be shaped: which facts a row shows, on how many lines, in which colours, and which keys do what.

## Decision

- One file, `ui.toml` beside `config.toml`, holds the theme, the row layout, the keys and the user's own commands. rexboard never writes it, so comments and order stay.
- Without the file nothing changes: the columns, the ANSI colours and the keymap of [6](0006-vim-keymap-from-one-table.md) are the defaults.
- The board reads the file again when it changes. A bad file keeps the last good look, and the board names the line.
- Layouts are tokens and simple rules, in herdr's words where both have the thing. No scripts or expressions.
- A key the user gives an action is taken from whatever had it. `esc`, `ctrl-c` and the digits cannot be moved, so there is always a way out.
- A command gets the row in its environment, never pasted into its text, since a title or a message is the agent's to choose.

## Consequences

- With a row layout the list has no column header, and `tui.json`'s `columns` and `widths` do nothing.
- The CLI's output does not change.
- Merging upstream needs care in `src/tui/theme.rs`, `keys.rs` and `view.rs`.

## Supersedes

The line on themes and layouts in [15](0015-scope-and-non-goals.md). Amends [6](0006-vim-keymap-from-one-table.md) and [8](0008-one-style-system.md).
