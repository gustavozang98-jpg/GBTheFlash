-- Living Leonida: Dynamic Traffic, Boats & Pedestrians (GTA VI 1.0.2.1 / VISE)
-- Dynamically scales road traffic, open-water boats, harbor/docked vessels,
-- sidewalk/scenario pedestrians, nightlife club crowds, and crowd chatter audio
-- from real-time clock (weekday vs weekend), live weather (sun, clouds, fog,
-- rain, thunder, hurricane), and game-verified Leonida harbor & nightlife zones.
--
-- Threading Contract:
--   All vise.native.call invocations run strictly inside vise.on_tick (and on_unload).
--   vise.ui.on_hud and vise.ui.on_menu only read cached tables and queue flags.

local MenuBridge = require("menu_bridge")

-- ---------------------------------------------------------------------------
-- 1. Constants, Verified Weather Hashes & Leonida Harbor / Nightlife Zones
-- ---------------------------------------------------------------------------
local VK_ALT = 0x12
local VK_L = 0x4C

local DAY_NAMES = { "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat" }

-- Verified GTA VI 1.0.2.1 weather hash lookup -> { label, sun (0..1), storm (0..1), wet (0..1), fog (0..1) }
type WeatherInfo = { label: string, sun: number, storm: number, wet: number, fog: number }

local WEATHER_TABLE: { [number]: WeatherInfo } = {}
local function reg_weather(key: string, label: string, sun: number, storm: number, wet: number, fog: number)
    local info: WeatherInfo = { label = label, sun = sun, storm = storm, wet = wet, fog = fog }
    WEATHER_TABLE[vise.joaat(key)] = info
    WEATHER_TABLE[vise.joaat(string.upper(key))] = info
end

reg_weather("extrasunny", "Extra Sunny", 1.00, 0.00, 0.00, 0.00)
reg_weather("sunny", "Sunny", 0.95, 0.00, 0.00, 0.00)
reg_weather("sun", "Sunny", 0.95, 0.00, 0.00, 0.00)
reg_weather("clear", "Limpo", 0.88, 0.00, 0.00, 0.00)
reg_weather("clouds", "Partly Cloudy", 0.50, 0.00, 0.00, 0.05)
reg_weather("cloudy", "Cloudy", 0.40, 0.05, 0.05, 0.10)
reg_weather("overcast", "Overcast", 0.20, 0.15, 0.15, 0.20)
reg_weather("wind", "Windy", 0.45, 0.25, 0.05, 0.05)
reg_weather("smog", "Hazy", 0.35, 0.05, 0.00, 0.45)
reg_weather("misty", "Misty", 0.20, 0.10, 0.15, 0.70)
reg_weather("fog", "Foggy", 0.10, 0.15, 0.15, 0.90)
reg_weather("foggy", "Foggy", 0.10, 0.15, 0.15, 0.90)
reg_weather("drizzle", "Drizzle", 0.05, 0.35, 0.55, 0.30)
reg_weather("rain", "Rain", 0.00, 0.65, 0.90, 0.35)
reg_weather("hail", "Hailstorm", 0.00, 0.85, 0.95, 0.45)
reg_weather("thunder", "Thunderstorm", 0.00, 0.92, 1.00, 0.45)
reg_weather("thunderstorm", "Thunderstorm", 0.00, 0.95, 1.00, 0.50)
reg_weather("hurricane", "Hurricane", 0.00, 1.00, 1.00, 0.65)
reg_weather("snow", "Cold Front", 0.10, 0.55, 0.50, 0.50)

type ZoneDef = { name: string, x: number, y: number, r: number, weight: number? }

-- Game-verified Leonida Nightlife / Club / Bar hotspots (extracted from levels.rpf)
local NIGHTLIFE_ZONES: { ZoneDef } = {
    { name = "Jack of Hearts Club", x = -687, y = 1211, r = 230, weight = 1.00 },
    { name = "Vault Club (Downtown)", x = -774, y = 476, r = 240, weight = 1.00 },
    { name = "South Beach Clubs (Doigt d'Or / Luv)", x = 1992, y = 1152, r = 290, weight = 1.05 },
    { name = "Ocean Beach Nightlife Strip", x = 1860, y = 860, r = 340, weight = 0.85 },
    { name = "South Beach Promenade", x = 1690, y = 420, r = 320, weight = 0.75 },
    { name = "Port Gellhorn Strip Club", x = -6372, y = 3579, r = 210, weight = 0.95 },
    { name = "Lake Leonida Biker Bar", x = -2024, y = 3901, r = 220, weight = 0.85 },
    { name = "Leonida Keys Waterfront Bar", x = -2256, y = -5267, r = 190, weight = 0.85 },
}

-- Game-verified Leonida Boat Harbors & Marinas (extracted from levels.rpf + real_garages)
local HARBOR_ZONES: { ZoneDef } = {
    { name = "Peacock Bay Marina", x = -920, y = -2324, r = 360 },
    { name = "Downtown South Harbor", x = -804, y = -1904, r = 280 },
    { name = "Manatee Harbor Marina", x = 890, y = 1742, r = 300 },
    { name = "North Beach East Docks", x = 1369, y = 1663, r = 190 },
    { name = "South Beach / Ocean Marina", x = 1156, y = 622, r = 290 },
    { name = "Royal Marina (South Beach)", x = 1395, y = -86, r = 260 },
    { name = "Vice City Port Docks", x = 1558, y = -655, r = 220 },
    { name = "Fisher Island North Marina", x = 1583, y = -1227, r = 240 },
    { name = "Fisher Island South Marina", x = 1563, y = -1621, r = 230 },
    { name = "Venetian Islands North Basin", x = 498, y = 1417, r = 320 },
    { name = "Venetian Islands East Basin", x = 901, y = 1357, r = 290 },
    { name = "Venetian Islands South Basin", x = 505, y = 320, r = 310 },
    { name = "Venetian Causeway Docks", x = 948, y = 137, r = 250 },
    { name = "Downtown North Marina", x = -95, y = 188, r = 290 },
    { name = "Mid-Bay Yacht Slips", x = -192, y = 942, r = 210 },
    { name = "Suburbs North Canal Docks", x = -1247, y = 1391, r = 190 },
    { name = "Suburbs North Basin", x = -996, y = 1702, r = 180 },
    { name = "Suburbs South Boatyard", x = -1144, y = -459, r = 230 },
    { name = "Virginia Keys Harbor", x = 580, y = -1667, r = 320 },
    { name = "Leisure Land Marina South", x = 383, y = 3246, r = 220 },
    { name = "Leisure Land Marina North", x = 404, y = 3680, r = 200 },
    { name = "Brian's Marina (Keys)", x = -2544, y = -5814, r = 210 },
    { name = "Key Lento West Harbor", x = -3237, y = -6518, r = 340 },
    { name = "Key Lento East Marina", x = -2175, y = -5868, r = 280 },
    { name = "Key Lento North Docks", x = -2272, y = -5321, r = 220 },
    { name = "South Bay Harbor (Keys)", x = -2882, y = -6200, r = 280 },
    { name = "Lake Leonida Marina", x = -1625, y = 4334, r = 200 },
    { name = "Port Gellhorn Harbor", x = -6585, y = 3152, r = 250 },
    { name = "Capri Marina", x = -6961, y = 662, r = 200 },
    { name = "Watson Bay West Harbor", x = -5178, y = -3293, r = 280 },
    { name = "Watson Bay East Docks", x = -4983, y = -2992, r = 220 },
}

-- 24-hour keyframe curves (hour 0..24, smoothly interpolated)
-- Weekday Road Traffic: packed morning (08:00) & evening (17:30) rush hours, quiet nights
local ROAD_WEEKDAY_CURVE = {
    { 0.0, 0.34 }, { 2.0, 0.22 }, { 4.0, 0.20 }, { 5.5, 0.45 },
    { 7.0, 1.30 }, { 8.2, 1.85 }, { 9.5, 1.55 }, { 11.5, 1.18 },
    { 13.5, 1.26 }, { 15.5, 1.38 }, { 17.5, 2.00 }, { 19.2, 1.50 },
    { 21.0, 0.96 }, { 22.5, 0.68 }, { 24.0, 0.34 },
}

-- Weekend Road Traffic: calmer mornings, lively midday/beach/evening cruises
local ROAD_WEEKEND_CURVE = {
    { 0.0, 0.48 }, { 2.5, 0.32 }, { 4.5, 0.22 }, { 7.0, 0.52 },
    { 9.5, 0.98 }, { 12.0, 1.38 }, { 15.0, 1.50 }, { 18.0, 1.45 },
    { 20.5, 1.22 }, { 22.5, 0.92 }, { 24.0, 0.48 },
}

-- General Sidewalk Pedestrians (non-club baseline)
local PED_CITY_CURVE = {
    { 0.0, 0.40 }, { 2.5, 0.22 }, { 4.5, 0.18 }, { 6.5, 0.55 },
    { 8.5, 1.15 }, { 11.0, 1.32 }, { 14.0, 1.48 }, { 17.0, 1.42 },
    { 19.5, 1.24 }, { 21.5, 0.92 }, { 23.0, 0.58 }, { 24.0, 0.40 },
}

-- Active Cruising Boats on Water (peaks sunny late-morning through afternoon, quiet at night)
local BOAT_WATER_CURVE = {
    { 0.0, 0.26 }, { 3.0, 0.18 }, { 5.5, 0.30 }, { 7.5, 0.72 },
    { 10.0, 1.45 }, { 13.0, 1.90 }, { 15.5, 1.85 }, { 18.0, 1.25 },
    { 20.0, 0.62 }, { 22.0, 0.36 }, { 24.0, 0.26 },
}

-- Nightlife / Club Crowd Curve (peaks 22:30 - 02:30!)
local CLUB_PEAK_CURVE = {
    { 0.0, 1.00 }, { 1.5, 1.00 }, { 2.8, 0.85 }, { 4.0, 0.35 },
    { 5.5, 0.05 }, { 12.0, 0.00 }, { 18.5, 0.10 }, { 20.5, 0.48 },
    { 22.0, 0.88 }, { 23.0, 1.00 }, { 24.0, 1.00 },
}

type PresetDef = {
    name: string,
    master: number,
    road_str: number,
    boat_str: number,
    club_str: number,
    weather_str: number,
    max_cap: number,
}

local PRESETS: { PresetDef } = {
    { name = "Realista (equilibrado)", master = 1.00, road_str = 1.00, boat_str = 1.00, club_str = 1.00, weather_str = 1.00, max_cap = 2.40 },
    { name = "Cinematográfico", master = 1.22, road_str = 1.25, boat_str = 1.25, club_str = 1.25, weather_str = 1.10, max_cap = 3.00 },
    { name = "Leve", master = 0.85, road_str = 0.85, boat_str = 0.90, club_str = 0.90, weather_str = 1.00, max_cap = 1.55 },
}

-- ---------------------------------------------------------------------------
-- 2. Math & Storage Helpers
-- ---------------------------------------------------------------------------
local function clamp(v: number, lo: number, hi: number): number
    if v ~= v then return lo end
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

local function lerp(a: number, b: number, t: number): number
    return a + (b - a) * clamp(t, 0.0, 1.0)
end

local function eval_curve(curve: { { number } }, hour_f: number): number
    local h = hour_f % 24.0
    for i = 1, #curve - 1 do
        local a = curve[i]
        local b = curve[i + 1]
        if h >= a[1] and h <= b[1] then
            local span = b[1] - a[1]
            if span <= 1e-6 then return a[2] end
            return lerp(a[2], b[2], (h - a[1]) / span)
        end
    end
    return curve[1][2]
end

local function load_bool(key: string, fallback: boolean): boolean
    local v = vise.storage.get(key)
    return if type(v) == "boolean" then v else fallback
end

local function load_num(key: string, fallback: number, lo: number, hi: number): number
    local v = vise.storage.get(key)
    if type(v) == "number" and v == v then
        return clamp(v, lo, hi)
    end
    return fallback
end

local function load_int(key: string, fallback: number, lo: number, hi: number): number
    return math.floor(load_num(key, fallback, lo, hi) + 0.5)
end

-- ---------------------------------------------------------------------------
-- 3. Persistent Settings & Live Telemetry State Tables
-- ---------------------------------------------------------------------------
local shared_cfg = require("portgb_mod_settings")
local portgb_cfg = shared_cfg["living-traffic"] or {}
local CFG = {
    enabled = portgb_cfg.enabled ~= false,
    preset_idx = load_int("preset_idx", 1, 1, #PRESETS),
    show_hud = portgb_cfg.hud == true,
    master_scale = portgb_cfg.master or 0.85,
    road_strength = load_num("road_strength", 1.00, 0.40, 1.80),
    boat_strength = load_num("boat_strength", 1.00, 0.40, 1.80),
    club_strength = load_num("club_strength", 1.00, 0.40, 1.80),
    weather_strength = load_num("weather_strength", 1.00, 0.00, 1.60),
    max_cap = portgb_cfg.cap or 1.35,
    audio_walla = portgb_cfg.audio ~= false,
}

-- User-pinned custom clubs/harbors persisted across sessions
local CUSTOM_CLUBS: { ZoneDef } = {}
local CUSTOM_HARBORS: { ZoneDef } = {}

local function load_custom_zones(key: string, dst: { ZoneDef })
    local saved = vise.storage.get(key)
    if type(saved) == "table" then
        for _, z in ipairs(saved) do
            if type(z) == "table" and type(z.x) == "number" and type(z.y) == "number" then
                table.insert(dst, {
                    name = if type(z.name) == "string" then z.name else "Custom Spot",
                    x = z.x,
                    y = z.y,
                    r = if type(z.r) == "number" then z.r else 220,
                    weight = 1.0,
                })
            end
        end
    end
end
load_custom_zones("custom_clubs", CUSTOM_CLUBS)
load_custom_zones("custom_harbors", CUSTOM_HARBORS)

local function save_cfg()
    vise.storage.set("enabled", CFG.enabled)
    vise.storage.set("preset_idx", CFG.preset_idx)
    vise.storage.set("show_hud", CFG.show_hud)
    vise.storage.set("master_scale", CFG.master_scale)
    vise.storage.set("road_strength", CFG.road_strength)
    vise.storage.set("boat_strength", CFG.boat_strength)
    vise.storage.set("club_strength", CFG.club_strength)
    vise.storage.set("weather_strength", CFG.weather_strength)
    vise.storage.set("max_cap", CFG.max_cap)
    vise.storage.set("audio_walla", CFG.audio_walla)
end

local STATE = {
    -- Clock & calendar
    hour = 12,
    minute = 0,
    dow = 3, -- 0=Sun, 5=Fri, 6=Sat
    is_weekend = false,
    is_club_weekend = false,
    -- Weather telemetry
    weather_label = "Limpo",
    sun_score = 0.85,
    storm_score = 0.0,
    wet_score = 0.0,
    fog_score = 0.0,
    rain_level = 0.0,
    wind_speed = 0.0,
    -- Player location & context
    px = 0.0,
    py = 0.0,
    pz = 0.0,
    has_pos = false,
    in_boat = false,
    near_water = false,
    water_blend = 0.0,
    harbor_blend = 0.0,
    harbor_name = "",
    club_blend = 0.0,
    club_name = "",
    context_label = "Ruas de Leonida",
    period_label = "Meio-dia",
    -- Target vs smoothed active multipliers
    t_road = 1.0,
    t_boat = 1.0,
    t_parked = 1.0,
    t_ped = 1.0,
    t_wander = 1.0,
    t_scenario = 1.0,
    t_walla = 0.5,
    s_road = 1.0,
    s_boat = 1.0,
    s_parked = 1.0,
    s_ped = 1.0,
    s_wander = 1.0,
    s_scenario = 1.0,
    s_walla = 0.5,
    random_boats_on = true,
    budget_level = 2,
    -- Timers & buffers
    poll_t = 0.0,
    menu_t = 0.0,
    b_water = buffer.create(16),
    b_wprev = buffer.create(8),
    b_wnext = buffer.create(8),
    b_wblend = buffer.create(8),
    key_l_prev = false,
    -- Queued UI actions
    pending_restore = false,
    pending_pin_club = false,
    pending_pin_harbor = false,
    pending_clear_pins = false,
    toast_text = nil :: string?,
    toast_t = 0.0,
}

local function show_toast(msg: string, dur: number?)
    STATE.toast_text = msg
    STATE.toast_t = dur or 2.5
end

-- ---------------------------------------------------------------------------
-- 4. Zone Proximity & Water Environment Detection (tick-only for natives)
-- ---------------------------------------------------------------------------
local function best_zone_blend(x: number, y: number, lists: { { ZoneDef } }): (number, string)
    local best_w = 0.0
    local best_name = ""
    for _, list in ipairs(lists) do
        for _, z in ipairs(list) do
            local dx = x - z.x
            local dy = y - z.y
            local d2 = dx * dx + dy * dy
            local outer = z.r * 1.45
            if d2 < outer * outer then
                local d = math.sqrt(d2)
                local inner = z.r * 0.65
                local blend = 1.0
                if d > inner then
                    blend = clamp(1.0 - (d - inner) / math.max(outer - inner, 1.0), 0.0, 1.0)
                end
                -- Smoothstep falloff
                blend = blend * blend * (3.0 - 2.0 * blend)
                local w = blend * (z.weight or 1.0)
                if w > best_w then
                    best_w = w
                    best_name = z.name
                end
            end
        end
    end
    return clamp(best_w, 0.0, 1.0), best_name
end

local function probe_water_near(px: number, py: number, pz: number): number
    -- Check 4 cardinal points 95m away to detect open water / shoreline proximity
    local hits = 0
    local ref_z = math.max(pz, 0.0) + 30.0
    local offsets = { { 0, 0 }, { 95, 0 }, { -95, 0 }, { 0, 95 }, { 0, -95 } }
    for _, off in ipairs(offsets) do
        buffer.fill(STATE.b_water, 0, 0, 16)
        local ok, hit = pcall(
            vise.native.call,
            "WATER::GET_WATER_HEIGHT_NO_WAVES",
            "v3,buf->b",
            px + off[1],
            py + off[2],
            ref_z,
            STATE.b_water
        )
        if ok and hit == true then
            local wz = buffer.readf32(STATE.b_water, 0)
            if wz == wz and wz > -15.0 and wz < 80.0 and math.abs(pz - wz) < 35.0 then
                hits += 1
            end
        end
    end
    return clamp(hits / 4.0, 0.0, 1.0)
end

local function poll_world_state()
    -- 1. Clock & Day of Week
    local ok_h, h = pcall(vise.native.call, "CLOCK::GET_CLOCK_HOURS", "->i32")
    local ok_m, m = pcall(vise.native.call, "CLOCK::GET_CLOCK_MINUTES", "->i32")
    local ok_d, dow = pcall(vise.native.call, "CLOCK::GET_CLOCK_DAY_OF_WEEK", "->i32")
    if ok_h and type(h) == "number" then STATE.hour = clamp(math.floor(h), 0, 23) end
    if ok_m and type(m) == "number" then STATE.minute = clamp(math.floor(m), 0, 59) end
    if ok_d and type(dow) == "number" then STATE.dow = clamp(math.floor(dow), 0, 6) end

    -- Weekend: Sat (6) & Sun (0); Club Weekend Nights: Fri night (5 after 19h), Sat (6), Sun early AM (0 before 5h)
    STATE.is_weekend = (STATE.dow == 0 or STATE.dow == 6)
    STATE.is_club_weekend = (STATE.dow == 5 and STATE.hour >= 19)
        or (STATE.dow == 6)
        or (STATE.dow == 0 and STATE.hour <= 5)

    -- 2. Live Weather (blend prev -> next via GET_CURR_WEATHER_STATE + live rain/wind!)
    local ok_r, rain = pcall(vise.native.call, "MISC::GET_RAIN_LEVEL", "->f32")
    local ok_w, wind = pcall(vise.native.call, "MISC::GET_WIND_SPEED", "->f32")
    STATE.rain_level = if ok_r and type(rain) == "number" then clamp(rain, 0.0, 1.0) else 0.0
    STATE.wind_speed = if ok_w and type(wind) == "number" then clamp(wind, 0.0, 60.0) else 0.0

    buffer.fill(STATE.b_wprev, 0, 0, 8)
    buffer.fill(STATE.b_wnext, 0, 0, 8)
    buffer.fill(STATE.b_wblend, 0, 0, 8)
    local ok_ws = pcall(
        vise.native.call,
        "MISC::GET_CURR_WEATHER_STATE",
        "buf,buf,buf->",
        STATE.b_wprev,
        STATE.b_wnext,
        STATE.b_wblend
    )
    local prev_h = 0
    local next_h = 0
    local wblend = 0.0
    if ok_ws then
        prev_h = buffer.readu32(STATE.b_wprev, 0)
        next_h = buffer.readu32(STATE.b_wnext, 0)
        wblend = clamp(buffer.readf32(STATE.b_wblend, 0), 0.0, 1.0)
    else
        local ok_p, ph = pcall(vise.native.call, "MISC::GET_PREV_WEATHER_TYPE_HASH_NAME", "->u32")
        if ok_p and type(ph) == "number" then prev_h = ph end
    end

    local w1 = WEATHER_TABLE[prev_h]
    local w2 = WEATHER_TABLE[next_h] or w1
    if w1 == nil and w2 ~= nil then w1 = w2 end

    if w1 ~= nil and w2 ~= nil then
        STATE.sun_score = lerp(w1.sun, w2.sun, wblend)
        STATE.storm_score = lerp(w1.storm, w2.storm, wblend)
        STATE.wet_score = lerp(w1.wet, w2.wet, wblend)
        STATE.fog_score = lerp(w1.fog, w2.fog, wblend)
        STATE.weather_label = if wblend >= 0.5 then w2.label else w1.label
    else
        -- Graceful fallback driven purely by live rain + wind sensors
        local rain_w = clamp(STATE.rain_level * 1.4, 0.0, 1.0)
        local wind_w = clamp((STATE.wind_speed - 7.0) / 14.0, 0.0, 1.0)
        STATE.wet_score = rain_w
        STATE.storm_score = clamp(math.max(rain_w * 0.85, wind_w), 0.0, 1.0)
        STATE.sun_score = clamp(1.0 - STATE.storm_score * 1.1, 0.0, 1.0)
        STATE.fog_score = 0.0
        if STATE.storm_score >= 0.80 then
            STATE.weather_label = "Tempestade"
        elseif STATE.wet_score >= 0.25 then
            STATE.weather_label = "Chuvoso"
        elseif STATE.wind_speed >= 10.0 then
            STATE.weather_label = "Ventoso"
        else
            STATE.weather_label = "Limpo"
        end
    end

    -- Reinforce rain/wind reality even if weather hash is an unmapped regional variant
    if STATE.rain_level > 0.12 then
        STATE.wet_score = math.max(STATE.wet_score, clamp(STATE.rain_level * 1.25, 0.0, 1.0))
        STATE.sun_score = math.min(STATE.sun_score, clamp(1.0 - STATE.rain_level * 1.8, 0.0, 1.0))
    end
    if STATE.wind_speed > 13.0 then
        STATE.storm_score = math.max(STATE.storm_score, clamp((STATE.wind_speed - 11.0) / 10.0, 0.0, 1.0))
    end

    -- 3. Player position, boat state, water proximity & Leonida hotspot detection
    local ok_ped, ped = pcall(vise.native.call, "PLAYER::PLAYER_PED_ID", "->h")
    if ok_ped and vise.native.handle_valid(ped) then
        local ok_pos, px, py, pz = pcall(vise.native.call, "ENTITY::GET_ENTITY_COORDS", "h,b->v3", ped, true)
        if ok_pos and type(px) == "number" and type(py) == "number" and type(pz) == "number" then
            STATE.px, STATE.py, STATE.pz = px, py, pz
            STATE.has_pos = true

            local ok_b, in_boat = pcall(vise.native.call, "PED::IS_PED_IN_ANY_BOAT", "h->b", ped)
            local ok_iw, in_water = pcall(vise.native.call, "ENTITY::IS_ENTITY_IN_WATER", "h->b", ped)
            STATE.in_boat = (ok_b and in_boat == true)

            local w_probe = probe_water_near(px, py, pz)
            if STATE.in_boat or (ok_iw and in_water == true) then
                STATE.water_blend = 1.0
            else
                STATE.water_blend = w_probe
            end
            STATE.near_water = STATE.water_blend >= 0.45

            STATE.harbor_blend, STATE.harbor_name = best_zone_blend(px, py, { HARBOR_ZONES, CUSTOM_HARBORS })
            STATE.club_blend, STATE.club_name = best_zone_blend(px, py, { NIGHTLIFE_ZONES, CUSTOM_CLUBS })
        end
    end
end

-- ---------------------------------------------------------------------------
-- 5. Core Dynamic Traffic, Boat, Harbor & Nightlife Scaling Solver
-- ---------------------------------------------------------------------------
local function compute_targets()
    local hour_f = STATE.hour + (STATE.minute / 60.0)
    local is_daylight = (hour_f >= 6.5 and hour_f <= 19.2)
    local daylight_factor = 0.0
    if hour_f >= 6.0 and hour_f <= 19.5 then
        local rise = clamp((hour_f - 6.0) / 2.2, 0.0, 1.0)
        local set = clamp((19.5 - hour_f) / 2.0, 0.0, 1.0)
        daylight_factor = math.min(rise, set)
    end

    -- Sunny boating factor (0..1): bright sunny weather + daytime!
    local sunny_day = clamp(STATE.sun_score * daylight_factor, 0.0, 1.0)
    local bad_weather = clamp(math.max(STATE.wet_score * 0.85, STATE.storm_score), 0.0, 1.0)
    local ws = CFG.weather_strength

    -- Period summary label for telemetry HUD
    if not STATE.is_weekend and ((hour_f >= 7.0 and hour_f <= 9.6) or (hour_f >= 16.2 and hour_f <= 19.0)) then
        STATE.period_label = if hour_f < 12.0 then "Pico da manhã" else "Pico da tarde"
    elseif hour_f >= 21.5 or hour_f <= 3.2 then
        STATE.period_label = if STATE.is_club_weekend then "Pico da vida noturna" else "Madrugada"
    elseif hour_f >= 11.0 and hour_f <= 16.2 then
        STATE.period_label = if sunny_day >= 0.65 then "Tarde ensolarada" else "Meio-dia"
    elseif hour_f >= 5.5 and hour_f < 11.0 then
        STATE.period_label = "Manhã"
    else
        STATE.period_label = "Noite"
    end

    -- 1. Road Vehicle Traffic (rush hour peaks vs quiet nights + weather dampening)
    local road_curve = if STATE.is_weekend then ROAD_WEEKEND_CURVE else ROAD_WEEKDAY_CURVE
    local raw_road = eval_curve(road_curve, hour_f)
    -- Apply user's Rush Hour strength around 1.0 pivot
    local road = 1.0 + (raw_road - 1.0) * CFG.road_strength
    -- Weather effect on roads: bright sun +5%, fog -15%, rain -12%, heavy storm/hurricane -48%
    local road_wx = 1.0 + (0.05 * sunny_day - 0.14 * STATE.fog_score - 0.12 * STATE.wet_score - 0.42 * STATE.storm_score) * ws
    road *= clamp(road_wx, 0.25, 1.15)

    -- 2. Active Open-Water Boats (random ambient vehicle channel!)
    local raw_boat = eval_curve(BOAT_WATER_CURVE, hour_f)
    local weekend_boat_bonus = if STATE.is_weekend and is_daylight then 1.20 else 1.00
    -- Sunny day pushes boats out onto the water; rain/storms empty the water!
    local boat_wx = 1.0 + (0.48 * sunny_day - 0.45 * STATE.fog_score - 0.65 * STATE.wet_score - 0.90 * STATE.storm_score) * ws
    local boat = (1.0 + (raw_boat - 1.0) * CFG.boat_strength) * weekend_boat_bonus * clamp(boat_wx, 0.06, 1.75)

    -- 3. Parked Vehicles / Docked Harbor Boats
    -- Baseline street parking: slightly fuller at night (people home/parked), moderate midday
    local parked_city = lerp(1.18, 0.92, daylight_factor) * (1.0 + 0.14 * bad_weather * ws)
    -- Inside/near a BOAT HARBOR: inverse of boating activity!!
    -- Bright sunny day -> harbors EMPTIER (0.22x-0.36x) because boats are out on the water!
    -- Night OR rain/storm -> harbors PACKED (1.55x-1.95x) because boats are tied up in port!
    local harbor_empty_factor = sunny_day * clamp(eval_curve(BOAT_WATER_CURVE, hour_f) / 1.65, 0.0, 1.0)
    local harbor_parked = lerp(1.68, 0.24, harbor_empty_factor)
    harbor_parked *= (1.0 + 0.24 * bad_weather * ws)
    harbor_parked = clamp(harbor_parked, 0.20, 2.10)

    local parked = lerp(parked_city, harbor_parked, STATE.harbor_blend)

    -- 4. Pedestrians (Sidewalk + Scenario + Nightlife Club Surges!)
    local ped_base = eval_curve(PED_CITY_CURVE, hour_f)
    -- Weather drives general sidewalk peds indoors during rain/storms, brings them out in sun
    local ped_wx = 1.0 + (0.18 * sunny_day - 0.20 * STATE.fog_score - 0.55 * STATE.wet_score - 0.80 * STATE.storm_score) * ws
    local ped = ped_base * clamp(ped_wx, 0.14, 1.25)
    local wander = clamp(ped, 0.12, 1.00)
    local scenario = clamp(ped * lerp(1.05, 0.35, bad_weather * ws), 0.12, 1.00)

    -- Nightlife / Club District Override:
    -- During peak club hours (21:30 - 03:30), clubs pack with crowds even while the rest of the city sleeps!
    local club_activity = eval_curve(CLUB_PEAK_CURVE, hour_f)
    if STATE.club_blend > 0.02 then
        local wknd_club = if STATE.is_club_weekend then 1.22 else 1.00
        -- Clubs stay lively even in light rain, only moderately dampened in severe storms
        local club_wx = clamp(1.0 - (0.18 * STATE.wet_score + 0.35 * STATE.storm_score) * ws, 0.45, 1.05)
        local club_ped_target = lerp(0.75, 2.35 * CFG.club_strength * wknd_club, club_activity) * club_wx
        ped = lerp(ped, math.max(ped, club_ped_target), STATE.club_blend)

        -- Keep club scenario lines/hangouts maxed during peak club hours
        local club_scen = lerp(0.65, 1.00, club_activity) * clamp(club_wx + 0.15, 0.55, 1.00)
        scenario = lerp(scenario, math.max(scenario, club_scen), STATE.club_blend)
        wander = lerp(wander, clamp(lerp(0.60, 1.00, club_activity), 0.20, 1.00), STATE.club_blend)

        -- Also boost drop-off/valet cars & parked cars right around clubs at peak hours!
        local club_road = lerp(road, math.max(road, 1.15 * wknd_club), club_activity * 0.75)
        local club_parked = lerp(parked, math.max(parked, 1.55 * wknd_club), club_activity * 0.85)
        road = lerp(road, club_road, STATE.club_blend)
        parked = lerp(parked, club_parked, STATE.club_blend)
    end

    -- 5. Active Boat / Coastal Water Context Enhancement
    -- When in a boat, near a harbor, or on open water, bias random ambient vehicle channel toward boating!
    local maritime_blend = math.max(STATE.harbor_blend, STATE.water_blend)
    local random_veh = lerp(road, boat, clamp(maritime_blend * 0.92, 0.0, 1.0))

    -- Disable random ambient boats only in extreme hurricane/severe gale storms
    STATE.random_boats_on = not (STATE.storm_score >= 0.94 and ws >= 0.5)

    -- 6. Master Scale & Safety Cap Clamping
    local ms = CFG.master_scale
    local cap = CFG.max_cap
    STATE.t_road = clamp(road * ms, 0.12, cap)
    STATE.t_boat = clamp(random_veh * ms, 0.05, cap)
    STATE.t_parked = clamp(parked * ms, 0.15, math.min(cap, 2.30))
    STATE.t_ped = clamp(ped * ms, 0.10, cap)
    STATE.t_wander = clamp(wander * ms, 0.10, 1.00)
    STATE.t_scenario = clamp(scenario * ms, 0.10, 1.00)
    STATE.t_walla = clamp((STATE.t_ped - 0.20) / 1.85, 0.10, 1.00)

    -- Vehicle population budget (0..3): raise to 3 when peak rush hour or sunny boating needs pool headroom
    local peak_v = math.max(STATE.t_road, STATE.t_boat, STATE.t_parked)
    if peak_v >= 1.35 then
        STATE.budget_level = 3
    elseif peak_v >= 0.65 then
        STATE.budget_level = 2
    else
        STATE.budget_level = 1
    end

    -- Human-readable active context badge for HUD/menu
    if STATE.club_blend >= 0.35 then
        STATE.context_label = "Vida noturna: " .. STATE.club_name
    elseif STATE.harbor_blend >= 0.35 then
        STATE.context_label = "Marina: " .. STATE.harbor_name
    elseif STATE.in_boat then
        STATE.context_label = "Água aberta"
    elseif STATE.near_water then
        STATE.context_label = "Orla"
    else
        STATE.context_label = "Ruas de Leonida"
    end
end

local function apply_density_natives()
    -- O limite do F10 ou do launcher vale também durante a interpolação.
    local population = shared_cfg.population or {}
    local traffic_limit = clamp(population.traffic or 1, 0, 1.5)
    local crowd_limit = clamp(population.crowd or 1, 0, 1.5)
    local veh_cap = math.min(CFG.max_cap, traffic_limit)
    local parked_limit = population.parked or -1
    if parked_limit < 0 then parked_limit = traffic_limit end
    local park_cap = math.min(2.30, CFG.max_cap, parked_limit)
    pcall(vise.native.call, "VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->", veh_cap)
    pcall(vise.native.call, "VEHICLE::_SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->", park_cap)
    pcall(vise.native.call, "VEHICLE::SET_VEHICLE_POPULATION_BUDGET", "i32->", STATE.budget_level)
    pcall(vise.native.call, "VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_ON_ROADS_THIS_FRAME", "f32->", math.min(STATE.s_road, veh_cap))
    pcall(vise.native.call, "VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", math.min(STATE.s_boat, veh_cap))
    pcall(vise.native.call, "VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", math.min(STATE.s_parked, park_cap))
    pcall(vise.native.call, "VEHICLE::SET_RANDOM_BOATS", "b->", traffic_limit > 0 and STATE.random_boats_on)
    STATE.traffic_owned = true
    pcall(vise.native.call, "PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", math.min(STATE.s_ped, crowd_limit))
    pcall(vise.native.call, "PED::_SET_WANDERING_PED_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", math.min(STATE.s_wander, crowd_limit))
    pcall(vise.native.call, "PED::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", "f32,f32->", math.min(STATE.s_scenario, crowd_limit, clamp(population.interior or 1, 0, 1)), math.min(STATE.s_scenario, crowd_limit))
    if CFG.audio_walla then
        pcall(vise.native.call, "AUDIO::SET_PED_WALLA_DENSITY", "f32,f32->", math.min(STATE.s_walla, crowd_limit), 1.0)
    end
end

local function restore_defaults(reason: string)
    if vise.native.available() then
        -- Ao desligar o ajuste dinâmico, preserve o limite escolhido no F10.
        local traffic_limit = math.min(1.0, math.max(0.0, (shared_cfg.population or {}).traffic or 1.0))
        pcall(vise.native.call, "VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->", traffic_limit)
        local parked_limit = (shared_cfg.population or {}).parked or -1
        if parked_limit < 0 then parked_limit = traffic_limit end
        pcall(vise.native.call, "VEHICLE::_SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->", parked_limit)
        pcall(vise.native.call, "VEHICLE::_CLEAR_PARKED_VEHICLE_DENSITY_MULTIPLIER", "->")
        pcall(vise.native.call, "VEHICLE::SET_VEHICLE_POPULATION_BUDGET", "i32->", 2)
        pcall(vise.native.call, "VEHICLE::SET_RANDOM_BOATS", "b->", traffic_limit > 0)
        pcall(vise.native.call, "PED::_RESET_PED_WALLA_DENSITY", "->")
    end
    vise.log("living_leonida_traffic: restored vanilla population defaults (" .. reason .. ")")
end

-- ---------------------------------------------------------------------------
-- 6. `vise-menu` Extensions Bridge (`F4` -> Extensions -> Living Leonida)
-- ---------------------------------------------------------------------------
local bridge = MenuBridge.new()
local menu_page = bridge:add_menu(
    "living_leonida_traffic",
    "Living Leonida: trânsito e pedestres",
    "Ajusta veículos, barcos e pedestres conforme horário, clima, marinas e vida noturna."
)

local function apply_preset(idx: number)
    local wrapped = ((idx - 1) % #PRESETS) + 1
    CFG.preset_idx = wrapped
    local p = PRESETS[wrapped]
    CFG.master_scale = p.master
    CFG.road_strength = p.road_str
    CFG.boat_strength = p.boat_str
    CFG.club_strength = p.club_str
    CFG.weather_strength = p.weather_str
    CFG.max_cap = p.max_cap
    save_cfg()
    show_toast("Perfil: " .. p.name, 2.0)
end

local function sync_menu_state()
    menu_page:set_toggle("mod_enabled", CFG.enabled)
    menu_page:set_toggle("show_hud", CFG.show_hud)
    menu_page:set_toggle("audio_walla", CFG.audio_walla)
    menu_page:set_label("cycle_preset", "Perfil: " .. PRESETS[CFG.preset_idx].name)
end

menu_page:add_toggle("mod_enabled", "Ajuste dinâmico ativo", "Liga ou desliga o ajuste dinâmico de trânsito, barcos e pedestres.", CFG.enabled, function(on: boolean)
    CFG.enabled = on
    save_cfg()
    if not on then
        STATE.pending_restore = true
    end
    sync_menu_state()
    show_toast(if on then "Ajuste de Living Leonida ligado" else "Trânsito original restaurado", 1.8)
end)
menu_page:add_toggle("show_hud", "Mostrar dados ao vivo", "Mostra horário, clima, região e multiplicadores de densidade no canto da tela.", CFG.show_hud, function(on: boolean)
    CFG.show_hud = on
    save_cfg()
    sync_menu_state()
end)
menu_page:add_toggle("audio_walla", "Ajustar áudio das multidões", "Aumenta as conversas ambientes nos horários movimentados e à noite.", CFG.audio_walla, function(on: boolean)
    CFG.audio_walla = on
    save_cfg()
    sync_menu_state()
end)
menu_page:add_action("cycle_preset", "Perfil: realista (equilibrado)", "Alterna entre os perfis realista, cinematográfico e leve.", function()
    apply_preset(CFG.preset_idx + 1)
    sync_menu_state()
end)
menu_page:add_action("pin_club", "Adicionar local à vida noturna", "Registra a posição atual como local de vida noturna, com pico entre 22h e 3h.", function()
    STATE.pending_pin_club = true
end)
menu_page:add_action("pin_harbor", "Adicionar local à marina", "Registra a posição atual como marina ou porto personalizado.", function()
    STATE.pending_pin_harbor = true
end)

sync_menu_state()
bridge:sync(true)

vise.events.on("vise.mods.restore_all", function()
    CFG.enabled = false
    STATE.pending_restore = true
    sync_menu_state()
end)

-- ---------------------------------------------------------------------------
-- 7. Main Tick Loop (all native calls run strictly here)
-- ---------------------------------------------------------------------------
vise.on_tick(function(dt: number)
    local shared = shared_cfg
    if STATE.config_revision ~= shared.revision then
        STATE.config_revision = shared.revision
        CFG.enabled = portgb_cfg.enabled ~= false
        CFG.master_scale = portgb_cfg.master or 0.85
        CFG.max_cap = portgb_cfg.cap or 1.35
        CFG.show_hud = portgb_cfg.hud == true
        CFG.audio_walla = portgb_cfg.audio ~= false
        if not CFG.enabled then STATE.pending_restore = true end
        compute_targets()
    end
    local step_dt = clamp(if dt > 0.0 then dt else (1.0 / 60.0), 0.001, 0.1)

    if STATE.toast_t > 0.0 then
        STATE.toast_t -= step_dt
        if STATE.toast_t <= 0.0 then STATE.toast_text = nil end
    end

    STATE.menu_t += step_dt
    if STATE.menu_t >= 0.30 then
        STATE.menu_t = 0.0
        bridge:poll()
    end

    if not vise.native.available() then
        return
    end

    if STATE.pending_restore then
        STATE.pending_restore = false
        restore_defaults("toggled_off")
    end

    -- Handle custom hotspot pinning requests
    if STATE.pending_pin_club and STATE.has_pos then
        STATE.pending_pin_club = false
        local idx = #CUSTOM_CLUBS + 1
        table.insert(CUSTOM_CLUBS, {
            name = "Custom Club #" .. tostring(idx),
            x = math.floor(STATE.px + 0.5),
            y = math.floor(STATE.py + 0.5),
            r = 220,
            weight = 1.0,
        })
        vise.storage.set("custom_clubs", CUSTOM_CLUBS)
        show_toast(string.format("Pinned Custom Club #%d at (%.0f, %.0f)", idx, STATE.px, STATE.py), 2.5)
    elseif STATE.pending_pin_harbor and STATE.has_pos then
        STATE.pending_pin_harbor = false
        local idx = #CUSTOM_HARBORS + 1
        table.insert(CUSTOM_HARBORS, {
            name = "Custom Harbor #" .. tostring(idx),
            x = math.floor(STATE.px + 0.5),
            y = math.floor(STATE.py + 0.5),
            r = 260,
        })
        vise.storage.set("custom_harbors", CUSTOM_HARBORS)
        show_toast(string.format("Pinned Custom Harbor #%d at (%.0f, %.0f)", idx, STATE.px, STATE.py), 2.5)
    elseif STATE.pending_clear_pins then
        STATE.pending_clear_pins = false
        table.clear(CUSTOM_CLUBS)
        table.clear(CUSTOM_HARBORS)
        vise.storage.set("custom_clubs", CUSTOM_CLUBS)
        vise.storage.set("custom_harbors", CUSTOM_HARBORS)
        show_toast("Locais personalizados removidos", 2.0)
    end

    -- Poll clock, weather, water, and zone proximity at 4 Hz (lightweight!)
    STATE.poll_t += step_dt
    if STATE.poll_t >= 0.25 then
        STATE.poll_t = 0.0
        poll_world_state()
        compute_targets()
    end

    if not CFG.enabled then
        return
    end

    -- Smooth exponential interpolation so density shifts gradually without abrupt pop-in!
    local alpha = clamp(1.0 - math.exp(-0.85 * step_dt), 0.0, 1.0)
    STATE.s_road += (STATE.t_road - STATE.s_road) * alpha
    STATE.s_boat += (STATE.t_boat - STATE.s_boat) * alpha
    STATE.s_parked += (STATE.t_parked - STATE.s_parked) * alpha
    STATE.s_ped += (STATE.t_ped - STATE.s_ped) * alpha
    STATE.s_wander += (STATE.t_wander - STATE.s_wander) * alpha
    STATE.s_scenario += (STATE.t_scenario - STATE.s_scenario) * alpha
    STATE.s_walla += (STATE.t_walla - STATE.s_walla) * alpha

    apply_density_natives()
end)

-- ---------------------------------------------------------------------------
-- 9. Compact Corner Telemetry Pill (Alt+L to toggle) — ZERO native calls!
-- ---------------------------------------------------------------------------
vise.ui.on_hud(function()
    if not CFG.show_hud and STATE.toast_text == nil then
        return
    end

    local vw, vh = vise.ui.viewport_size()
    if type(vw) ~= "number" or type(vh) ~= "number" or vw <= 0 or vh <= 0 then
        vw, vh = 1920, 1080
    end

    if CFG.show_hud then
        local w = 382
        local h = 72
        local x = vw - w - 24
        local y = 24

        -- Accent color reflects current active context!
        local ar, ag, ab = 0.22, 0.84, 0.96 -- Leonida cyan default
        if not CFG.enabled then
            ar, ag, ab = 0.55, 0.58, 0.64
        elseif STATE.club_blend >= 0.35 then
            ar, ag, ab = 0.96, 0.32, 0.78 -- Vice neon magenta for nightlife!
        elseif STATE.harbor_blend >= 0.35 or STATE.in_boat then
            ar, ag, ab = 0.18, 0.90, 0.70 -- Tropical aqua for harbors/boating!
        elseif STATE.storm_score >= 0.55 then
            ar, ag, ab = 0.48, 0.68, 0.98 -- Storm blue
        elseif STATE.s_road >= 1.50 then
            ar, ag, ab = 0.98, 0.66, 0.22 -- Rush hour amber
        end

        vise.ui.draw_rect(x, y, w, h, 0.04, 0.06, 0.09, 0.80, 7.0)
        vise.ui.draw_rect(x, y, 4, h, ar, ag, ab, 0.96, 2.0)

        local day_str = DAY_NAMES[STATE.dow + 1] or "Day"
        local header = string.format(
            "LIVING LEONIDA  |  %s %02d:%02d  |  %s",
            day_str,
            STATE.hour,
            STATE.minute,
            STATE.weather_label
        )
        vise.ui.draw_text(x + 14, y + 7, header, ar, ag, ab, 1.0)

        local line2 = string.format("%s  (%s)", STATE.context_label, STATE.period_label)
        vise.ui.draw_text(x + 14, y + 27, line2, 0.93, 0.96, 0.99, 0.96)

        local park_lbl = if STATE.harbor_blend >= 0.35 then "Dock" else "Park"
        local line3 = if CFG.enabled
            then string.format("Road %.2fx | Boat %.2fx | %s %.2fx | Ped %.2fx",
                STATE.s_road, STATE.s_boat, park_lbl, STATE.s_parked, STATE.s_ped)
            else "PAUSED (Vanilla population active)  |  F4 to enable"
        vise.ui.draw_text(x + 14, y + 48, line3, 0.78, 0.85, 0.92, 0.94)
    end

    if STATE.toast_text ~= nil then
        local tw = vise.ui.measure_text(STATE.toast_text)
        local bw = (if type(tw) == "number" and tw > 0 then tw else #STATE.toast_text * 8) + 32
        local bx = (vw - bw) * 0.5
        local by = vh - 110
        vise.ui.draw_rect(bx, by, bw, 34, 0.04, 0.06, 0.09, 0.88, 6.0)
        vise.ui.draw_rect(bx, by, 4, 34, 0.22, 0.84, 0.96, 0.98, 2.0)
        vise.ui.draw_text(bx + 15, by + 9, STATE.toast_text, 0.96, 0.98, 1.00, 1.0)
    end
end)

-- ---------------------------------------------------------------------------
-- 10. Clean Unload & Hot-Reload Restoration
-- ---------------------------------------------------------------------------
vise.on_unload(function(reason: string)
    restore_defaults("unload: " .. tostring(reason))
end)

vise.log(string.format(
    "living_leonida_traffic: ready (%d nightlife zones, %d boat harbors | Alt+L HUD | F4 Tuner)",
    #NIGHTLIFE_ZONES + #CUSTOM_CLUBS,
    #HARBOR_ZONES + #CUSTOM_HARBORS
))
