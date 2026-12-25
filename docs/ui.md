# Look and keys

`$XDG_CONFIG_HOME/rexboard/ui.toml`, else `~/.config/rexboard/ui.toml`, changes how the board and `pick` look and which keys they take. Every part is optional, and without the file nothing changes.

An open board reads the file again within half a second of a save. While the file is bad the board keeps its last good look (the defaults, when it has just opened), the top bar says `ui.toml bad: line 7`, and the footer says why until the next key.

```toml
[theme]
name = "catppuccin-latte"
custom = { accent = "#ff8800" }

[list]
rows = [
  ["number", "state_icon", "session", "tab", "age"],
  [{ token = "msg", dim = true }],
]

[keys]
quit = ["q", "Q"]

[[keys.command]]
key = "L"
command = "lazygit"
```

## Theme

`name` is `terminal` (the default: your terminal's own colours), `catppuccin`, `catppuccin-latte`, `tokyo-night`, `gruvbox`, `gruvbox-light`, `nord`, `dracula` or `one-dark`.

`custom` sets single colours over it: `text`, `muted`, `accent`, `red` (blocked, errors), `green` (done), `yellow` (working), `selection_bg` and `panel_bg`. A colour is `#RRGGBB`, `#RGB`, an ANSI name such as `cyan`, or `reset` for the terminal's own; `panel_bg = "reset"` keeps your terminal's background under a theme. The full view of a pane keeps the pane's colours.

## Rows

Each inner list of `rows` is one line of a row, at most 8 lines of 24 tokens. A token with nothing to show goes with its separator, and a line with no token left goes too. The column header goes; `o` and a letter still sorts.

| Token | Shows |
| --- | --- |
| `number` | The number its digits pick |
| `mark` | `*`, or the pane's letter |
| `state_icon`, `state_text` | The state, as the columns draw it |
| `age`, `turn` | Time in state; how long the last turn took |
| `agent`, `model`, `effort` | The harness, its model and its effort |
| `ctx`, `tok`, `cost`, `5h` | The usage figures |
| `host`, `session`, `tab`, `pane` | Where it is |
| `title`, `msg` | The pane's title; the agent's message |
| `$name` | An [extension](extensions.md)'s field, by name or id |

`number`, `mark` and `state_icon` are followed by one space, and lines under them start where the text after them does. Other tokens are parted by `separator`, by default ` · `. `gap` is the blank lines under each row, 0 to 3.

A token can be a table with `fg`, `bold`, `dim`, `width` (cut or padded to that many cells, so tokens line up as columns) and `rules`:

```toml
[list]
gap = 1
separator = "  "
rows = [
  ["state_icon", { token = "pane", width = 20, bold = true }, { token = "age", rules = [
    { gt = 3600, fg = "#ff0000", bold = true },
    { gt = 600, fg = "yellow" },
  ] }],
  [{ token = "host", rules = [{ equals = "local", hide = true }] }, "msg"],
]

[list.rows_by_agent]
codex = [["state_icon", "agent", "pane"]]
```

A rule has one of `equals`, `contains`, `starts_with` (add `ignore_case = true` to ignore case), `gt` or `lt`, and any of `fg`, `bold`, `dim` and `hide = true`. The first that matches wins, and reads the whole value, before it is cut. `gt` and `lt` read `age` and `turn` in seconds, `ctx` and `5h` in percent, `tok` in tokens and `cost` in dollars; other tokens match only when they are a plain number.

`rows_by_agent` replaces `rows` for one agent, by the word `agent` shows for it.

## Keys

`[keys]` gives an action one key or a list, instead of its usual ones; `[]` leaves it none. A key you use is taken from the action that had it. Two of your own on one key is an error.

A key is a character, `space`, `enter`, `tab`, `shift+tab`, `backspace`, `delete`, an arrow (`up`), `home`, `end`, `pageup`, `pagedown`, `f1` to `f12`, or `ctrl+d`. Two keys in a row are parted by a space: `g t`. `esc`, `ctrl+c` and the digits always do what they do.

The actions, whose usual keys are in [TUI](tui.md#keys):

- Moving: `down`, `up`, `first`, `last`, `screen_top`, `screen_middle`, `screen_bottom`, `half_page_down`, `half_page_up`, `page_down`, `page_up`, `next_group`, `previous_group`, `next_needs_you`, `previous_needs_you`, `next_marked`
- The row: `jump`, `back`, `full`, `answer`, `seen`, `close`, `copy_message`, `copy_place`, `favorite`, `letter`, `actions`
- The list: `filter`, `status`, `sort`, `next_view`, `previous_view`, `keep_group`, `fold_toggle`, `fold_open`, `fold_close`, `open_all`, `fold_all`
- The board: `card`, `card_down`, `card_up`, `command_line`, `reconnect`, `help`, `quit`

`down`, `up`, `first`, `last`, the page keys, `answer`, `jump` and `quit` (back to the board) change the full view's keys too.

**Hangul.** With the two-set Korean input source on, a letter no key binds counts as the key it was typed with: `ㅂ` is `q` and `ㅓ` is `j`. Shift changes only the letters it changes in Korean, so `G` and `N` still need the Latin input source. Text you type into `/`, `:` or an answer stays Hangul.

## Your own commands

```toml
[[keys.command]]
key = "L"
command = "lazygit"
description = "git"

[[keys.command]]
key = "B"
type = "background"
command = "printf '%s' \"$REXBOARD_ROW_MSG\" | pbcopy"
```

A command runs under `/bin/sh -lc`. It takes the board's terminal until it exits; with `type = "background"` it runs behind the board and its output is dropped. A failure shows in the footer. `description` is what `?` calls it. `pick` runs none.

It runs on the machine the board runs on. For a row on that machine it starts in the directory of the pane's program; for a row on another host it starts where the board did.

The selected row is in its environment: `REXBOARD_ROW_KEY`, `_HOST`, `_SESSION`, `_SESSION_ID`, `_TAB`, `_PANE`, `_BLOCK`, `_TITLE`, `_AGENT`, `_STATE`, `_MSG` and, on this machine, `_CWD`. Quote them: a title or a message is whatever the agent wrote.
