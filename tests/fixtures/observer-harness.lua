-- Runs src/lua/lib.lua and observer.lua against a stand-in for Rex's Lua API, then replays events.
-- Usage: lua observer-harness.lua <src/lua dir> [detached]. Each line printed is "<type> <block id>",
-- and with `detached`, which follows detached panes, also the window it names (- for none).
local dir = assert(arg[1], "usage: observer-harness.lua <src/lua dir>")

local follow = arg[2] == "detached"
local handlers = {}
local failing = false
local blocks = { { block_id = "boot", creator_name = "com.superlogical.terminal", placement = "detached" } }
rex = {
  args = follow and { detached = true } or nil,
  json = {
    encode = function(line)
      local block = line.block and line.block.block_id or line.block_id or line.id or ""
      local out = line.type .. " " .. block
      if line.type == "snapshot" then
        for _, b in ipairs(line.sessions[1].detached or {}) do out = out .. "detached:" .. b.block_id end
      elseif follow and line.window_id then
        out = out .. " " .. (line.window_id == "" and "-" or line.window_id)
      end
      return out
    end,
  },
  block = { call = function() return {} end },
  on = function(name, fn) handlers[name] = fn end,
  every = function() end,
  call = function(method)
    if method == "session.list_blocks" then
      if failing then return nil, "failed" end
      return { blocks = blocks }
    end
    if method == "session.list" then return { sessions = { { session_id = "s" } } } end
    if method == "session.view" then return { windows = { { window_id = "w" } } } end
    return {}
  end,
}

local function load_all(...)
  local source = {}
  for _, name in ipairs({ ... }) do
    local file = assert(io.open(dir .. "/" .. name))
    source[#source + 1] = file:read("*a")
    file:close()
  end
  assert(load(table.concat(source, "\n"), "observer"))()
end
load_all("lib.lua", "observer.lua")

local function block(id, placement, window)
  return { block_id = id, creator_name = "com.superlogical.terminal", placement = placement, window_id = window or "w" }
end
local function fire(name, ev)
  ev.session_id = "s"
  if handlers[name] then handlers[name](nil, ev) end
end

if follow then
  -- A pane is announced detached, moves into a window and out again on one row, and closes.
  blocks = { block("boot", "detached"), block("task", "detached") }
  fire("block_created", { block_id = "task" })
  fire("session_view_changed", {})
  blocks = { block("boot", "detached"), block("task", "placed") }
  fire("session_view_changed", {})
  blocks = { block("boot", "detached"), block("task", "detached") }
  fire("window_closed", { window_id = "w" })
  fire("session_view_changed", {})
  -- A late block_closed for a pane that is still listed is ignored; a real close is not.
  fire("block_closed", { block_id = "task" })
  blocks = { block("boot", "detached") }
  fire("block_closed", { block_id = "task" })
  return
end

blocks = { block("late", "detached") }
fire("block_created", { block_id = "late" })
fire("session_view_changed", {})
blocks = { block("late", "placed") }
fire("session_view_changed", {})
fire("session_view_changed", {})

blocks = { block("late", "placed"), block("now", "placed") }
fire("block_created", { block_id = "now" })

blocks = { block("late", "placed"), block("now", "placed"), block("gone", "detached") }
fire("block_created", { block_id = "gone" })
fire("block_closed", { block_id = "gone" })
blocks = { block("late", "placed"), block("now", "placed") }
fire("session_view_changed", {})

local kept = { block("late", "placed"), block("now", "placed") }
local function plus(...)
  local out = {}
  for i, b in ipairs(kept) do out[i] = b end
  for _, b in ipairs({ ... }) do out[#out + 1] = b end
  return out
end
blocks = plus(block("dup", "detached"))
fire("session_created", { session = { session_id = "s" } })
blocks = plus(block("boot", "detached"), block("dup", "placed"))
fire("block_created", { block_id = "dup" })
fire("session_view_changed", {})

blocks = plus(block("boot", "placed"), block("dup", "placed"))
fire("session_view_changed", {})
fire("session_view_changed", {})

-- A block that moves to another window is moved, and before its old window closes, or the board
-- would drop it with that window. One that is detached leaves, and is announced once when placed.
local rest = plus(block("boot", "placed"), block("dup", "placed"))
local function with(extra)
  local out = {}
  for i, b in ipairs(rest) do out[i] = b end
  out[#out + 1] = extra
  return out
end
blocks = with(block("mv", "placed"))
fire("block_created", { block_id = "mv" })
blocks = with(block("mv", "placed", "w2"))
fire("session_view_changed", {})
fire("session_view_changed", {})
blocks = with(block("mv", "placed", "w3"))
fire("window_closed", { window_id = "w2" })
blocks = with(block("mv", "detached"))
fire("session_view_changed", {})
fire("session_view_changed", {})
blocks = with(block("mv", "placed", "w1"))
fire("session_view_changed", {})
fire("session_view_changed", {})

-- A pane renamed in Rex sends only a session view change, so its label is compared with the one
-- announced: a changed or cleared label is announced once, the same one is not announced again.
local function named(id, label)
  local b = block(id, "placed")
  b.label = label
  return b
end
rest[#rest + 1] = block("mv", "placed", "w1")
blocks = with(named("nm", "old"))
fire("block_created", { block_id = "nm" })
fire("session_view_changed", {})
blocks = with(named("nm", "new"))
fire("session_view_changed", {})
fire("session_view_changed", {})
blocks = with(named("nm", nil))
fire("session_view_changed", {})
fire("session_view_changed", {})

-- A pane a person closes in Rex leaves the session's blocks at once, but Rex holds it about a minute
-- for undo before block_closed. It leaves the board when it leaves the list, and comes back if undone.
rest[#rest + 1] = named("nm", nil)
blocks = with(block("undo", "placed"))
fire("block_created", { block_id = "undo" })
blocks = with(nil)
fire("session_view_changed", {})
fire("session_view_changed", {})
blocks = with(block("undo", "placed"))
fire("session_view_changed", {})
blocks = with(nil)
fire("session_view_changed", {})
fire("block_closed", { block_id = "undo" })

-- A failed list_blocks call drops nothing. A block_closed that comes after an undo placed the pane
-- again is ignored; a pane that is still placed when its block_closed comes is not left behind.
blocks = with(block("undo", "placed"))
fire("session_view_changed", {})
failing = true
fire("session_view_changed", {})
fire("window_closed", { window_id = "w9" })
fire("block_closed", { block_id = "undo" })
failing = false
fire("block_closed", { block_id = "undo" })
fire("session_view_changed", {})
blocks = with(nil)
fire("session_view_changed", {})
