local assdraw = require "mp.assdraw"
local overlay = mp.create_osd_overlay("ass-events")
local label = ""
local shown = false
local ready = false

local function clock(t)
    local s = math.floor(t or 0)
    if s >= 3600 then
        return string.format("%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
    end
    return string.format("%d:%02d", s / 60, s % 60)
end

local function draw()
    if not shown then
        return
    end
    local w, h = mp.get_osd_size()
    if not w or h == 0 then
        return
    end
    overlay.res_y = 480
    overlay.res_x = 480 * w / h
    local cx, y = overlay.res_x / 2, 430
    local ass = assdraw.ass_new()
    local function shape(color, alpha, border)
        ass:new_event()
        ass:append(string.format("{\\an7\\pos(0,0)\\shad0\\bord%d\\3c&H45403D&\\1c&H%s&\\1a&H%s&}", border, color, alpha))
        ass:draw_start()
    end
    local function text(x, ty, align, value)
        ass:new_event()
        ass:append(string.format("{\\an%d\\pos(%d,%d)\\shad0\\bord0\\fs20\\1c&HFFFFFF&}", align, x, ty))
        ass:append(value:gsub("[{}\\]", ""))
    end
    local position, length = mp.get_property_number("time-pos", 0), mp.get_property_number("duration", 0)
    shape("15100E", "10", 1)
    ass:round_rect_cw(cx - 290, y - 28, cx + 290, y + 28, 28)
    ass:draw_stop()
    shape("FFFFFF", "00", 0)
    if mp.get_property_bool("pause") then
        ass:rect_cw(cx - 266, y - 9, cx - 260, y + 9)
        ass:rect_cw(cx - 254, y - 9, cx - 248, y + 9)
    else
        ass:move_to(cx - 266, y - 10)
        ass:line_to(cx - 248, y)
        ass:line_to(cx - 266, y + 10)
    end
    ass:draw_stop()
    text(cx - 176, y, 6, clock(position))
    text(cx + 200, y, 4, clock(length))
    shape("FFFFFF", "BF", 0)
    ass:round_rect_cw(cx - 160, y - 3, cx + 184, y + 3, 3)
    ass:draw_stop()
    if length > 0 then
        shape("FFFFFF", "00", 0)
        ass:round_rect_cw(cx - 160, y - 3, cx - 154 + 338 * math.min(position / length, 1), y + 3, 3)
        ass:draw_stop()
    end
    if label ~= "" then
        shape("15100E", "10", 1)
        ass:round_rect_cw(cx - 140, y - 78, cx + 140, y - 38, 20)
        ass:draw_stop()
        text(cx, y - 58, 5, label)
    end
    overlay.data = ass.text
    overlay:update()
end

local hide = mp.add_timeout(2.5, function()
    label = ""
    shown = mp.get_property_bool("pause")
    draw()
    if not shown then
        overlay:remove()
    end
end)

local function show(text)
    if not ready then
        return
    end
    label = text or ""
    shown = true
    draw()
    hide:kill()
    hide:resume()
end

local function track(kind, name)
    mp.observe_property("current-tracks/" .. kind, "native", function(_, t)
        show(name .. ": " .. (t and (t.title or t.lang or t.id) or "off"))
    end)
end

mp.add_key_binding(nil, "show", function() show() end)
mp.observe_property("pause", "bool", function() show() end)
mp.register_event("seek", function() show() end)
track("sub", "Subtitles")
track("audio", "Audio")
mp.add_periodic_timer(0.5, draw)
mp.register_event("playback-restart", function()
    mp.add_timeout(0.3, function() ready = true end)
end)
mp.add_periodic_timer(60, function()
    local control = not mp.get_property_bool("pause") and io.open("/run/pspi-gamepad/control", "r+")
    if control then
        control:write("wake\n")
        control:close()
    end
end)
