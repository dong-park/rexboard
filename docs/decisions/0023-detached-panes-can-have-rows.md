# 23. Detached panes can have rows

**Status:** Accepted, 2026-12-30

## Context

Rex lets a block run in no window. Tools use that to keep agents working in the background without a tab each, and those agents ask questions and finish turns like any other. The board read only placed blocks, so it never said that one of them needed you. An extension cannot add them: it annotates rows and makes none ([4](0004-extensions-not-a-built-in-core.md)).

## Decision

- `[panes] detached` in `config.toml`, off by default. Off, the observers run and print exactly as before.
- On, a detached pane has a row when it has a status record or runs a known agent. A detached shell has none, since there is no window to have left it open in.
- The row is the same row wherever the pane is. Detaching is a move to window `""`, so age and seen stay.
- `ls --json` says `"detached": true` with an empty `window_id` and `tab`. The word `detached` in `WHERE` is the board's, not the data's.
- A jump needs a window to show, so it makes one: a new window in the pane's own session, never a split beside something you are using. Rex cannot open a window around an existing block, so the window opens with a placeholder that closes once the pane is beside it. Nothing moves until the Rex app is found, and a refused jump detaches the pane again.

## Consequences

- A tool that detached the pane finds it placed after a jump. The pane keeps its id and session, so the tool can move or detach it as before, which closes the window.
- Closing the window a jump opened closes the agent in it, as with any window.
- A jump makes four more Rex calls for a detached pane, and none for a placed one.

## Supersedes

Narrows [15](0015-scope-and-non-goals.md): a jump may open a window for a detached pane. Every other write to labels or layout stays out.
