local w = hl.get_active_window()
if not w or not w.mapped or w.hidden or w.pinned or (w.fullscreen or 0) ~= 0 then return end
local m = w.monitor
if not m then return end
local window = hl.dsp.window
if profile == "auto" then
    if w.floating then hl.dispatch(window.float({action = "unset", window = w})) end
    hl.dispatch(window.move({direction = side, window = w}))
    return
end
local r = m.reserved
local x, y = m.x + r.left, m.y + r.top
local width, height = m.size.width - r.left - r.right, m.size.height - r.top - r.bottom
local halfW, halfH = math.floor(width / 2), math.floor(height / 2)
if side == "left" then width = halfW
elseif side == "right" then x, width = x + halfW, width - halfW
elseif side == "up" then height = halfH
else y, height = y + halfH, height - halfH end
if not w.floating then hl.dispatch(window.float({action = "set", window = w})) end
hl.dispatch(window.resize({x = width, y = height, window = w}))
hl.dispatch(window.move({x = x, y = y, window = w}))
