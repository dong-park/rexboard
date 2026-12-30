local term = "com.superlogical.terminal"

local function list(t)
  local out = {}
  for i, v in ipairs(t or {}) do out[i] = v end
  return out
end

local function block(api, session_id, b)
  local args = { session_id = session_id, block_id = b.block_id }
  local status = api.block.call(term, "program_status", args)
  local title = api.block.call(term, "title", args)
  local process = api.block.call(term, "process", args)
  local fg = process and process.foreground or {}
  return {
    block_id = b.block_id,
    label = b.label,
    records = list(status and status.records),
    title = title and title.title,
    process = { name = fg.name, argv0 = fg.argv0, cwd = fg.cwd, pid = fg.pid },
  }
end

-- Whether the board follows a pane: one in a window, and one in none when the caller asked for
-- detached panes. Every placement but "placed" is no window, as Rex's API says to read it.
local function followed(b)
  return b.placement == "placed" or (rex.args and rex.args.detached) == true
end

-- The window a pane is in; "" for a detached one, which is how every line and the board name it.
local function window_of(b)
  return b.placement == "placed" and b.window_id or ""
end

local function session_entry(api, s, placed)
  local view = api.call("session.view", { session_id = s.session_id }) or {}
  local listed = api.call("session.list_blocks", { session_id = s.session_id }) or {}
  local windows, by_id = {}, {}
  for _, w in ipairs(view.windows or {}) do
    local win = { window_id = w.window_id, label = w.label, blocks = {} }
    windows[#windows + 1] = win
    by_id[w.window_id] = win
  end
  local detached
  for _, b in ipairs(listed.blocks or {}) do
    if b.creator_name == term and followed(b) then
      local window, blocks = window_of(b), nil
      if window == "" then
        detached = detached or {}
        blocks = detached
      elseif by_id[window] then
        blocks = by_id[window].blocks
      end
      if blocks then
        blocks[#blocks + 1] = block(api, s.session_id, b)
        if placed then placed[b.block_id] = { session = s.session_id, window = window, label = b.label } end
      end
    end
  end
  return { session_id = s.session_id, label = s.label, windows = windows, detached = detached }
end

local function snapshot(api, placed)
  local _, err = api.call("session.attach_all", { event_scope = "session" })
  if err then error(err, 0) end
  local sessions = {}
  for _, s in ipairs(api.call("session.list").sessions or {}) do
    sessions[#sessions + 1] = session_entry(api, s, placed)
  end
  return { sessions = sessions }
end
