-- Lands the Rex app on one pane: focus the pane on the server that owns it, then ask the app to
-- select its session. Returns { ok = true }, or { ok = false, step, error } or { ok = false, code }.
-- Runs after app.lua, which defines `a`, `fail`, `apps_in`, `labels` and `local_app`.
local remote = a.host ~= "local"
local api = remote and rex.server(a.host) or rex

-- This machine's app as clients of a remote server: every app connection from this machine's node.
local function remote_app()
  local me, err = api.call("server.whoami")
  local node = me and me.principal and me.principal.node
  if not node then return nil, fail("server.whoami", err or ("no Tailscale identity on " .. a.host)) end
  local list, lerr = api.call("client.list")
  if not list then return nil, fail("client.list", lerr) end
  local mine = {}
  for _, c in ipairs(apps_in(list)) do
    if c.principal and c.principal.node == node then mine[#mine + 1] = c end
  end
  if #mine == 0 then return nil, { ok = false, code = "not_connected", host = a.host } end
  return mine
end

local conns, why
if remote then conns, why = remote_app() else conns, why = local_app() end
if not conns then return why end

-- A detached pane goes into a new window of its session first. Rex has no call that does it: a new
-- window starts with new blocks, and a detached block is placed only beside another one. So the
-- window opens with a placeholder, the pane is placed beside it, and the placeholder closes.
-- Returns the pane's window and whether this call placed it; someone else may have by now.
local function place()
  local listed, lerr = api.call("session.list_blocks", { session_id = a.session_id })
  if not listed then return nil, fail("session.list_blocks", lerr) end
  for _, b in ipairs(listed.blocks or {}) do
    if b.block_id == a.block_id and b.placement == "placed" then return b.window_id, false end
  end
  local made, merr = api.call("session.new_window", {
    session_id = a.session_id,
    focus = false,
    window_label = a.label,
    layout = { block = {
      flavor = "com.superlogical.terminal.shell",
      options = { command = { "cat" }, shell = "none" },
    } },
  })
  if not made then return nil, fail("session.new_window", merr) end
  local placeholder = made.block_ids[1]
  local _, verr = api.call("session.move_block", {
    session_id = a.session_id, block_id = a.block_id, anchor_block_id = placeholder,
  })
  -- With the pane not placed this closes the window too.
  local _, cerr = api.call("block.close", { session_id = a.session_id, block_id = placeholder })
  if verr then return nil, fail("session.move_block", verr) end
  if cerr then return nil, fail("block.close", cerr) end
  return made.window_id, true
end

-- focus_block acts only on a session this stream is attached to.
local _, aerr = api.call("session.attach", { session_id = a.session_id })
if aerr then return fail("session.attach", aerr) end
local window, here = a.window_id, false
if a.detached then
  local at, answer = place()
  if not at then return answer end
  window, here = at, answer
end
-- A jump that fails leaves a pane it placed detached again, as it was.
local function undone(reply)
  if here then api.call("session.detach_block", { session_id = a.session_id, block_id = a.block_id }) end
  return reply
end
local _, ferr = api.call("session.focus_block", { session_id = a.session_id, block_id = a.block_id })
if ferr then return undone(fail("session.focus_block", ferr)) end

-- A connection without the window answers not_supported at once; the next one may have it. Any
-- other failure, a timeout included, stops here, so a slow app is never asked twice at once.
local function declined(err)
  return tostring(err):find("code=not_supported", 1, true) ~= nil
end

local last
for _, app in ipairs(conns) do
  local _, perr = api.call("client.perform", {
    client_id = app.client_id,
    action = "session.select",
    args = { session_id = a.session_id, window_id = window },
    origin = "api",
    -- Under rexboard's 10s limit on rex do, so an app that does not answer fails here with its
    -- own reason, and rexboard decides whether to ask again.
    timeout_ms = a.select_ms or 5000,
  })
  if not perr then return { ok = true } end
  -- An app that did not answer in time may still switch, and rexboard may ask again.
  if tostring(perr):find("code=timeout", 1, true) then return fail("session.select", perr) end
  if not declined(perr) then return undone(fail("session.select", perr)) end
  last = perr
end
return undone({ ok = false, code = "no_window", step = "session.select", error = tostring(last) })
