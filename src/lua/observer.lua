local function emit(line)
  line.v = 1
  print(rex.json.encode(line))
end

local function ids(t)
  local out = {}
  for i, v in ipairs(t or {}) do out[i] = v end
  if #out > 0 then return out end
end

local block_events = {
  program_status_changed = function(ev)
    return { type = "status", record_id = ev.id, record = ev.record }
  end,
  program_status_removed = function(ev)
    return { type = "status_removed", ids = ids(ev.ids), reason = ev.reason }
  end,
  title_changed = function(ev)
    return { type = "title", title = ev.title }
  end,
  process_changed = function(ev)
    if ev.foreground then
      return { type = "process", name = ev.foreground.name, argv0 = ev.foreground.argv0, cwd = ev.foreground.cwd, pid = ev.foreground.pid }
    end
  end,
  child_exited = function(ev)
    return { type = "child_exited", exit_code = ev.exit_code }
  end,
}

rex.on("block_event", function(_, ev)
  local shape = block_events[ev.name]
  local line = shape and shape(ev)
  if line then
    line.session_id, line.block_id = ev.session_id, ev.block_id
    emit(line)
  end
end)

-- Every terminal block the board has a row for, with the session and window it was announced in.
local placed = {}

-- nil when the call fails, so a failed call is not read as every block closed.
local function terminal_blocks(session_id)
  local listed = rex.call("session.list_blocks", { session_id = session_id })
  if not listed then return end
  local out = {}
  for _, b in ipairs(listed.blocks or {}) do
    if b.creator_name == term then out[#out + 1] = b end
  end
  return out
end

-- Rex sends block_created before it places the block, and no event of its own when a block moves
-- to another window or is detached; each changes the session view. So the session's blocks are
-- compared with what was announced: a block newly placed is announced, one in another window is
-- moved, and one no longer placed leaves the board and is announced again once it is placed.
-- A renamed pane sends nothing else either, so a placed block's label is compared the same way.
-- When detached panes are followed, detaching is a move to window "" and placing is a move back,
-- so the board keeps the row and what it knows of it.
local function reconcile(session_id)
  local blocks = terminal_blocks(session_id)
  if not blocks then return end
  local listed = {}
  for _, b in ipairs(blocks) do
    listed[b.block_id] = true
    local id, at, window = b.block_id, placed[b.block_id], window_of(b)
    if not followed(b) then
      if at then
        placed[id] = nil
        emit({ type = "block_closed", session_id = session_id, block_id = id })
      end
    elseif not at then
      placed[id] = { session = session_id, window = window, label = b.label }
      emit({ type = "block_created", session_id = session_id, window_id = window,
        block = block(rex, session_id, b) })
    else
      if at.window ~= window then
        at.window = window
        emit({ type = "block_moved", session_id = session_id, block_id = id, window_id = window })
      end
      if (at.label or "") ~= (b.label or "") then
        at.label = b.label
        emit({ type = "label", kind = "block", session_id = session_id, id = id, label = b.label })
      end
    end
  end
  -- A pane a person closes leaves the list at once; Rex holds it about a minute for undo before
  -- block_closed. It leaves the board now, and an undo places it again.
  local gone = {}
  for id, at in pairs(placed) do
    if at.session == session_id and not listed[id] then gone[#gone + 1] = id end
  end
  table.sort(gone)
  for _, id in ipairs(gone) do
    placed[id] = nil
    emit({ type = "block_closed", session_id = session_id, block_id = id })
  end
end

rex.on("block_created", function(_, ev) reconcile(ev.session_id) end)
rex.on("session_view_changed", function(_, ev) reconcile(ev.session_id) end)

-- The block_closed Rex sends a minute after a close can come after an undo placed the pane again.
-- A failed call counts as placed; the next reconcile drops the pane once it is listed as gone.
local function still_followed(session_id, block_id)
  local blocks = terminal_blocks(session_id)
  if not blocks then return true end
  for _, b in ipairs(blocks) do
    if b.block_id == block_id then return followed(b) end
  end
end

rex.on("block_closed", function(_, ev)
  if placed[ev.block_id] and still_followed(ev.session_id, ev.block_id) then return end
  placed[ev.block_id] = nil
  emit({ type = "block_closed", session_id = ev.session_id, block_id = ev.block_id })
end)
rex.on("window_created", function(_, ev)
  emit({ type = "window_created", session_id = ev.session_id, window_id = ev.window_id, label = ev.label })
end)
rex.on("window_closed", function(_, ev)
  -- A block moved out of this window is announced first, or the board would drop it with the window.
  reconcile(ev.session_id)
  emit({ type = "window_closed", session_id = ev.session_id, window_id = ev.window_id })
end)
rex.on("session_label_changed", function(_, ev)
  emit({ type = "label", kind = "session", session_id = ev.session_id, id = ev.session_id, label = ev.label })
end)
rex.on("window_label_changed", function(_, ev)
  emit({ type = "label", kind = "window", session_id = ev.session_id, id = ev.window_id, label = ev.label })
end)
rex.on("active_window_changed", function(_, ev)
  emit({ type = "active_window", session_id = ev.session_id, window_id = ev.window_id })
end)
rex.on("session_created", function(_, ev)
  if ev.session then emit({ type = "session_created", session = session_entry(rex, ev.session, placed) }) end
end)
rex.on("session_destroyed", function(_, ev)
  for id, at in pairs(placed) do
    if at.session == ev.session_id then placed[id] = nil end
  end
  emit({ type = "session_destroyed", session_id = ev.session_id })
end)
rex.every(30, function() emit({ type = "tick" }) end)

local snap = snapshot(rex, placed)
local version = rex.call("server.version")
snap.type, snap.rex_version = "snapshot", version and version.rex_version
emit(snap)
