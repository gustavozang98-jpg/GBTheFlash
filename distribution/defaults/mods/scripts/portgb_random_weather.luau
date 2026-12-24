local weather = {
    {"High pressure", "am_highpressure", 0, 31},
    {"High pressure, cool", "am_highpressure_cool", 0, 1},
    {"Sunny", "am_sunny", 0, 31},
    {"Clear", "am_clear", 0, 31},
    {"Clear, cool", "am_clear_cool", 0, 25},
    {"Scattered clouds", "am_scattered_clouds", 1, 31},
    {"Cloudy", "am_clouds", 2, 29},
    {"Mixed", "am_mixed", 2, 31},
    {"Mixed, heavy", "am_mixed_heavy", 3, 25},
    {"Bright overcast", "am_overcast_bright", 2, 31},
    {"Light overcast", "am_overcast_light", 3, 1},
    {"Overcast", "am_overcast", 3, 25},
    {"Haze", "am_haze", 1, 25},
    {"Haze, cool", "am_haze_cool", 1, 9},
    {"Heavy haze", "am_veryhaze", 2, 9},
    {"Misty", "am_misty", 2, 23},
    {"Patchy mist", "am_patchymist", 2, 23},
    {"Fog", "am_fog", 3, 23},
    {"Dense fog", "am_veryfoggy", 4, 23},
    {"Sea fog", "am_seafog", 3, 23},
    {"Drizzle", "am_drizzle", 3, 31},
    {"Shower", "am_shower", 4, 31},
    {"Clearing shower", "am_shower_clear", 3, 28},
    {"Mixed shower", "am_shower_mixed", 4, 28},
    {"Heavy mixed shower", "am_shower_mixedh", 4, 28},
    {"Thin shower", "am_shower_thin", 3, 28},
    {"Thick shower", "am_shower_thick", 5, 28},
    {"Convection", "am_convection", 4, 31},
    {"Rain", "am_rain", 5, 29},
    {"Heavy shower", "am_heavyshowera", 5, 25},
    {"Long heavy shower", "am_heavyshowerb", 6, 25},
    {"Heavy rain", "am_heavyrain", 6, 29},
    {"Thunder", "am_thunder", 6, 25},
    {"Thick thunder", "am_thunder_thick", 7, 24},
    {"Lightning", "am_thunder_lightning", 7, 25},
    {"Thunderstorm", "am_thunder_storm", 7, 25},
    {"Tropical storm", "am_tropical_storm", 8, 25},
    {"Hurricane", "am_hurricane", 9, 17},
    {"Sandstorm", "sandstorm", 5, 1},
    {"Hail", "hail", 6, 1},
}
-- Adaptation of Random Weather 1.4.1 for the VISE Luau host.
-- The original license accompanies the source.
local suffix = {"", "_w", "_sp", "_su", "_au"}
local last, hour_seen, hours, due, elapsed, windy = nil, nil, 0, 0, 0, false
local enabled = false
if vise.events and vise.events.on then
    vise.events.on("portgb:weather:state", function(p)
        if type(p) == "table" then enabled = p.enabled == true end
    end)
end
local function call(name, signature, ...)
    local ok, result = pcall(vise.native.call, name, signature, ...)
    return ok, result
end
local function hash(text)
    local h = 0
    for i = 1, #text do
        h = bit32.band(h + string.byte(string.lower(text), i), 0xffffffff)
        h = bit32.band(h + bit32.lshift(h, 10), 0xffffffff)
        h = bit32.bxor(h, bit32.rshift(h, 6))
    end
    h = bit32.band(h + bit32.lshift(h, 3), 0xffffffff)
    h = bit32.bxor(h, bit32.rshift(h, 11))
    return bit32.band(h + bit32.lshift(h, 15), 0xffffffff)
end
local function change()
    local candidates = {}
    for i, w in ipairs(weather) do
        if i ~= last and (not last or math.abs(w[3] - weather[last][3]) <= 3) then
            local weight = last and ({6,6,3,1})[math.abs(w[3] - weather[last][3]) + 1] or 1
            for _ = 1, weight do table.insert(candidates, i) end
        end
    end
    if #candidates == 0 then return end
    local i = candidates[math.random(1, #candidates)]
    local w, looks = weather[i], {}
    for bit = 0, 4 do
        if bit32.band(w[4], bit32.lshift(1, bit)) ~= 0 then table.insert(looks, bit + 1) end
    end
    if #looks == 0 then return end
    local name = w[2] .. suffix[looks[math.random(1, #looks)]]
    if not vise.native.available() then return end
    local ok = call("MISC::SET_WEATHER_TYPE", "u32,b,b,b,f32,b,b->", hash(name), false, false, true, 30.0, false, false)
    if not ok then return end
    last = i
    local wind_ok = call("MISC::SET_WIND_SPEED", "f32->", 1.0 + 1.2 * w[3] + math.random())
    windy = wind_ok
    due = math.random(1, w[3] >= 6 and 2 or 4)
    hours = 0
    vise.log("PortGB Random Weather: " .. w[1])
end
vise.on_tick(function(dt)
    if not enabled then
        if windy then
            call("MISC::SET_WIND_SPEED", "f32->", -1.0)
            call("MISC::CLEAR_WEATHER_TYPE_PERSIST", "->")
            call("MISC::CLEAR_OVERRIDE_WEATHER", "->")
            windy = false
        end
        last, hour_seen, hours, due, elapsed = nil, nil, 0, 0, 0
        return
    end
    elapsed += dt
    if elapsed < 1 then return end
    elapsed = 0
    local ok, hour = call("CLOCK::GET_CLOCK_HOURS", "->i32")
    if not ok or type(hour) ~= "number" then return end
    if hour_seen == nil then hour_seen = hour else
        if hour_seen == hour then return end
        hour_seen = hour
        hours += 1
    end
    if last and hours < due then return end
    local _, faded = call("CAMERA::IS_SCREEN_FADED_OUT", "->b")
    local _, cutscene = call("CUTSCENE::IS_CUTSCENE_ACTIVE", "->b")
    if faded or cutscene then return end
    change()
end)
vise.on_unload(function()
    if windy then
        call("MISC::SET_WIND_SPEED", "f32->", -1.0)
        call("MISC::CLEAR_WEATHER_TYPE_PERSIST", "->")
        call("MISC::CLEAR_OVERRIDE_WEATHER", "->")
    end
end)
