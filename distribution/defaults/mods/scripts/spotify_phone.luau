-- Spotify phone app for GTA VI (VISE). Draws the app on the phone screen; the
-- Spotify work is done by plugins/spotify_phone.asi through the event bus:
--   we emit  "spotify:cmd"   { cmd = "...", ... }
--   we get   "spotify:state" / "spotify:list" / "spotify:error"
-- Sound is the game's only: it plays through the Spotify radio station
-- (earbuds on foot, car radio) of the bundled vi_radio.asi, never on the PC.
-- Needs enable_overlay = true in vise.ini.
--
-- Controls: D-pad left/right = buttons, up/down = volume (player) or list,
-- A / Enter = select, B / Backspace = back. F8 opens the app anywhere.
-- The gear (top right of the player, → after the Library button) opens the settings.

local VERSION = "1.2.0"
local HOTKEY = 0
-- State is read locally by the .asi (Windows media controls, < 1 ms, no
-- network), so polling only while the app is open costs next to nothing.
local POLL_SECONDS = 1.5
local DIR = "spotify_phone/"
local LOGO = DIR .. "icon.png"
-- The Spotify tile is a tile of its own that opens a real phone app page (the stock
-- Weather app's), which the app then covers. The game then knows an app is open:
-- B goes back to the home natively and the home's buttons stay with the app.
-- 0 = the old overlay tile (no native page).
local NATIVE_PAGE_APP = 0x5E18DE2B -- Météo

-- Colours are built once: nothing is allocated per frame.
local GREEN = { 0.12, 0.84, 0.38, 1 }
local WHITE = { 1, 1, 1, 1 }
local BLACK = { 0, 0, 0, 1 }
local GREY = { 0.70, 0.70, 0.70, 1 }
local DIM = { 0.33, 0.33, 0.33, 1 }
local BG = { 0.07, 0.07, 0.07, 0.98 }
local CARD = { 0.16, 0.16, 0.16, 1 }
local SEL = { 1, 1, 1, 0.09 }
local LIKED = { 0.29, 0.20, 0.84, 1 }
local TOAST_BG = { 0.20, 0.20, 0.20, 0.97 }
local GLOW = {} -- soft green wash at the top of the player
for i = 0, 9 do
    GLOW[i + 1] = { 0.11, 0.42, 0.24, 0.30 * (1 - i / 10) }
end
local BUTTON_X = { 0.04, 0.27, 0.5, 0.73, 0.96 } -- player buttons, fraction of the width

-- ---------------------------------------------------------------- state --

local st: any = { logged_in = false, spotify = true, playing = false, title = "", artist = "", cover = "",
    progress_ms = 0, duration_ms = 0, shuffle = false, volume = -1, routed = false, radio_mod = true }
local st_at = 0.0 -- clock when st arrived, to move the progress bar between polls
local clock = 0.0
local visible = false
local native_page = false -- shown over a real app page opened from the tile
local screen = "player" -- player | library | tracks | login | search | results | settings
local focus = 3 -- player buttons: 1 shuffle, 2 prev, 3 play, 4 next, 5 library, 6 settings (gear)
local library: { any } = {}
local lib_sel = 1
local tracks: { any } = {}
local tracks_sel = 1
local tracks_ctx = ""
local tracks_name = ""
local toast = ""
local toast_left = 0.0
local vol_left = 0.0
local poll_left = 0.0
local loading = false

-- search: typed on the keyboard, or with the on-screen keyboard on a gamepad
local SEARCH_ROW = { name = "Buscar", sub = "Uma música, um artista", search = true }
local KEYS = {
    { "a", "b", "c", "d", "e", "f", "g", "h", "i", "j" },
    { "k", "l", "m", "n", "o", "p", "q", "r", "s", "t" },
    { "u", "v", "w", "x", "y", "z", "0", "1", "2", "3" },
    { "4", "5", "6", "7", "8", "9", "esp", "<-", "OK" }, -- OK is two keys wide
}
local MAX_QUERY = 40
local query = ""
local kx, ky = 1, 1
local results: { any } = {}
local res_sel = 1

local function cmd(name: string, extra: { [string]: any }?)
    local p: { [string]: any } = extra or {}
    p.cmd = name
    vise.events.emit("spotify:cmd", p)
end

local function say(msg: string)
    toast = msg
    toast_left = 4.0
end

-- ---------------------------------------------------------------- language --

-- Chosen in the settings (gear), kept by VISE between games (vise.storage). English unless the
-- player picks French. L(fr, en) returns one of two constant strings: nothing is built per frame.
local lang = "pt-BR"
do
    local ok, v = pcall(function()
        return vise.storage.get("lang_v2")
    end)
    if ok and (v == "fr" or v == "en" or v == "pt-BR") then
        lang = v
    end
end

local PORTGB_PT_BR: { [string]: string } = {
    ["NOW PLAYING"] = "TOCANDO AGORA",
    ["Game sound"] = "Som do jogo",
    ["No sound"] = "Sem som",
    ["Open Spotify on your PC"] = "Abra o Spotify no PC",
    ["Nothing playing"] = "Nada tocando",
    ["Sound in your earbuds / car radio"] = "Som nos fones / rádio do carro",
    ["To play: earbuds or car radio on Spotify"] = "Para ouvir, sintonize o Spotify nos fones ou no carro",
    ["vi_radio.asi missing"] = "vi_radio.asi ausente",
    ["Search"] = "Buscar",
    ["A song, an artist"] = "Uma música, um artista",
    ["Play all"] = "Tocar tudo",
    ["Liked Songs"] = "Músicas curtidas",
    ["Loading..."] = "Carregando...",
    ["Nothing here"] = "Nada por aqui",
    ["Song, artist..."] = "Música, artista...",
    ["spc"] = "esp",
    ["A type  X erase  Y search  B back"] = "A digitar  X apagar  Y buscar  B voltar",
    ["Your Library"] = "Sua biblioteca",
    ["Once only: link your account"] = "Vincule sua conta uma vez",
    ["for your playlists and the volume"] = "para acessar playlists e volume",
    ["Sign in"] = "Entrar",
    ["Opens in your browser (Alt+Tab)"] = "Abre no navegador (Alt+Tab)",
    ["Language"] = "Idioma",
    ["Keep keys from the game"] = "Reservar teclas do jogo",
    ["On"] = "Ligado",
    ["Off"] = "Desligado",
    ["Settings"] = "Configurações",
    ["A: change    B: back"] = "A: alterar    B: voltar",
    ["Sign in in your browser (Alt+Tab)"] = "Entre no navegador (Alt+Tab)",
    ["Volume: link your account (Library)"] = "Volume: vincule sua conta em Biblioteca",
    ["Put your earbuds or the car radio on the Spotify station"] = "Sintonize o Spotify nos fones ou no rádio do carro",
    ["vi_radio.asi (the one in this mod) not found"] = "vi_radio.asi deste mod não encontrado",
    ["Refused: Premium needed, or another account's playlist"] = "Recusado: exige Premium ou a playlist pertence a outra conta",
    ["No device: open Spotify on your PC"] = "Sem dispositivo: abra o Spotify no PC",
    ["Account not linked: Library > Sign in"] = "Conta não vinculada: Biblioteca > Entrar",
    ["Go on in your browser (Alt+Tab)"] = "Continue no navegador (Alt+Tab)",
    ["Sign-in timed out"] = "Tempo de entrada esgotado",
    ["Internal error"] = "Erro interno",
    ["Unknown command"] = "Comando desconhecido",
    ["Network"] = "Rede",
    ["Browser"] = "Navegador",
    ["Error"] = "Erro",
}

local function L(fr: string, en: string): string
    return if lang == "fr" then fr elseif lang == "en" then en else (PORTGB_PT_BR[en] or en)
end

local function set_lang(v: string)
    lang = v
    pcall(function()
        vise.storage.set("lang_v2", v)
    end)
end

-- Keys kept from the game while the app uses them (settings). Off = the .asi never touches how
-- the launcher reads the keyboard and pads: for other mods that do the same (compatibility).
local block_keys = true
do
    local ok, v = pcall(function()
        return vise.storage.get("block_keys")
    end)
    if ok and v == false then
        block_keys = false
    end
end

-- The .asi writes its messages in French: the known ones are put into English here.
local BRIDGE_EN: { { string } } = {
    { "^Mets tes écouteurs ou la radio sur Spotify", "Put your earbuds or the car radio on the Spotify station" },
    { "^vi_radio%.asi %(version fournie%) introuvable", "vi_radio.asi (the one in this mod) not found" },
    { "^Refusé: Premium requis ou playlist d'un autre compte", "Refused: Premium needed, or another account's playlist" },
    { "^Aucun appareil: ouvre Spotify sur ton PC", "No device: open Spotify on your PC" },
    { "^Compte non relié : Bibliothèque > Se connecter", "Account not linked: Library > Sign in" },
    { "^Continue dans le navigateur %(Alt%+Tab%)", "Go on in your browser (Alt+Tab)" },
    { "^connexion expirée", "Sign-in timed out" },
    { "^erreur interne", "Internal error" },
    { "^commande inconnue", "Unknown command" },
    { "^réseau", "Network" },
    { "^navigateur", "Browser" },
    { "^erreur", "Error" },
}

local function bridge_text(msg: string): string
    if lang == "fr" then
        return msg
    end
    for _, t in ipairs(BRIDGE_EN) do
        local s, n = string.gsub(msg, t[1], t[2], 1)
        if n > 0 then
            return s
        end
    end
    return msg
end

-- ---------------------------------------------------------------- draw helpers --

-- Where the drawing goes: VISE's overlay (the app opened with the hotkey), or `rec`, the list
-- of shapes the .asi turns into the picture on the 3D phone. Only official VISE functions are
-- used in this script; the 3D phone and the keys kept from the game are the .asi's (src/phone).
local rec: { string }? = nil
-- Fonts on the 3D phone: the .asi draws them (Segoe UI) and gives each letter's width, in
-- 1/10000 of the font size. These ids never meet VISE's own.
local PHONE_W, PHONE_H = 512, 1024
local PHONE_FONTS: any = { title = 9001, body = 9002, row = 9003, small = 9004, smallb = 9005 }
local FONT_INFO: { [number]: { size: number, bold: boolean } } = {
    [9001] = { size = 44, bold = true },
    [9002] = { size = 30, bold = false },
    [9003] = { size = 28, bold = true },
    [9004] = { size = 24, bold = false },
    [9005] = { size = 22, bold = true },
}
local letter_widths: { [boolean]: { [number]: number } } = { [true] = {}, [false] = {} }

-- Width of a text. VISE's sandbox has no utf8 library: the letters are decoded by hand.
local function measure(s: string, f: number?): number
    local info = if f ~= nil then FONT_INFO[f] else nil
    if info == nil then
        return (vise.ui.measure_text(s, f))
    end
    local widths = letter_widths[info.bold]
    local sum, i, n = 0, 1, #s
    while i <= n do
        local b = string.byte(s, i)
        local code, len = b, 1
        if b >= 0xF0 then
            code, len = b - 0xF0, 4
        elseif b >= 0xE0 then
            code, len = b - 0xE0, 3
        elseif b >= 0xC0 then
            code, len = b - 0xC0, 2
        end
        for k = 1, len - 1 do
            code = code * 64 + (string.byte(s, i + k) or 0x80) % 64
        end
        sum += widths[code] or 5000
        i += len
    end
    return sum * info.size / 10000
end

local hex_of: { [any]: string } = {} -- the colours are the constant tables above
local function hex4(r: number, g: number, b: number, a: number): string
    return string.format("%02x%02x%02x%02x", math.floor(r * 255 + 0.5), math.floor(g * 255 + 0.5),
        math.floor(b * 255 + 0.5), math.floor(a * 255 + 0.5))
end
local function hex(c: { number }): string
    local h = hex_of[c]
    if h == nil then
        h = hex4(c[1], c[2], c[3], c[4])
        hex_of[c] = h
    end
    return h
end

local function outline(x: number, y: number, w: number, h: number, r: number, g: number, b: number, a: number,
    round: number, thick: number)
    if rec ~= nil then
        table.insert(rec, string.format("o %.1f %.1f %.1f %.1f %s %.1f %.1f", x, y, w, h, hex4(r, g, b, a), round, thick))
    else
        vise.ui.draw_rect_outline(x, y, w, h, r, g, b, a, round, thick)
    end
end

local function image(file: string, x: number, y: number, w: number, h: number, a: number): boolean
    if rec ~= nil then
        table.insert(rec, string.format("i %.1f %.1f %.1f %.1f %.2f %s", x, y, w, h, a, file))
        return true
    end
    return vise.ui.draw_image(file, x, y, w, h, 1, 1, 1, a)
end

-- Fonts for the current phone size, loaded once per size (a missing font file
-- is retried every 2 s, not every frame). nil = the overlay's default font.
local F: any = {}
local fonts_h = -1
local fonts_retry = 0.0
local fit_cache: { [string]: { [number]: string } } = {}
local fit_count = 0

local function fonts_for(H: number)
    if rec ~= nil then
        F = PHONE_FONTS
        fonts_h = -1
        return F
    end
    local ok = F.title ~= nil and F.body ~= nil and F.row ~= nil and F.small ~= nil and F.smallb ~= nil
    if H == fonts_h and (ok or clock < fonts_retry) then
        return F
    end
    local function load(file: string, k: number): number?
        return vise.ui.load_font(DIR .. "fonts/" .. file, math.floor(H * k))
    end
    F = {
        title = load("segoeuib.ttf", 0.043),
        body = load("segoeui.ttf", 0.030),
        row = load("segoeuib.ttf", 0.028),
        small = load("segoeui.ttf", 0.024),
        smallb = load("segoeuib.ttf", 0.022),
    }
    fonts_h = H
    fonts_retry = clock + 2.0
    fit_cache = {} -- text widths change with the fonts
    fit_count = 0
    return F
end

local function rect(x: number, y: number, w: number, h: number, c: { number }, r: number?)
    if rec ~= nil then
        if w > 0 and h > 0 then
            table.insert(rec, string.format("r %.1f %.1f %.1f %.1f %s %.1f", x, y, w, h, hex(c), r or 0))
        end
        return
    end
    vise.ui.draw_rect(x, y, w, h, c[1], c[2], c[3], c[4], r)
end

local function line(x1: number, y1: number, x2: number, y2: number, c: { number }, t: number?)
    if rec ~= nil then
        table.insert(rec, string.format("l %.1f %.1f %.1f %.1f %s %.1f", x1, y1, x2, y2, hex(c), t or 1))
        return
    end
    vise.ui.draw_line(x1, y1, x2, y2, c[1], c[2], c[3], c[4], t)
end

-- align: 0 left, 1 centre, 2 right
local function text(x: number, y: number, s: string, c: { number }, f: number?, align: number?)
    if align == 1 or align == 2 then
        local w = measure(s, f)
        x -= if align == 1 then w / 2 else w
    end
    if rec ~= nil then
        local info = FONT_INFO[f or 9004] or FONT_INFO[9004]
        table.insert(rec, string.format("t %.1f %.1f %d %d %s ", x, y, info.size, if info.bold then 1 else 0, hex(c))
            .. (string.gsub(s, "%c", " ")))
        return
    end
    vise.ui.draw_text(x, y, s, c[1], c[2], c[3], c[4], f)
end

-- Shorten s with "..." until it fits maxw (never splits a UTF-8 character).
-- Measured once per text and width, then cached (no string building per frame).
local function fit(s: any, f: number?, maxw: number): string
    local t = if type(s) == "string" then s else tostring(s or "")
    local k = (f or 0) * 100000 + math.floor(maxw)
    local per = fit_cache[t]
    if per ~= nil and per[k] ~= nil then
        return per[k]
    end
    if per == nil then
        if fit_count > 400 then -- songs come and go: keep the cache small
            fit_cache = {}
            fit_count = 0
        end
        per = {}
        fit_cache[t] = per
        fit_count += 1
    end
    local out = t
    if measure(t, f) > maxw then
        local n = #t
        out = ""
        while n > 1 do
            n -= 1
            while n > 1 and bit32.band(string.byte(t, n + 1) or 0, 0xC0) == 0x80 do
                n -= 1
            end
            local cand = string.sub(t, 1, n) .. "..."
            if measure(cand, f) <= maxw then
                out = cand
                break
            end
        end
    end
    per[k] = out
    return out
end

-- A message on two lines at most, cut at a space; the second line is shortened with "..." if
-- needed. Worked out once per message and width.
local wrap_cache: { [string]: { string } } = {}
local wrap_count = 0
local function wrap2(s: string, f: number?, maxw: number): (string, string)
    local key = s .. "\0" .. tostring(f) .. "\0" .. tostring(math.floor(maxw))
    local hit = wrap_cache[key]
    if hit ~= nil then
        return hit[1], hit[2]
    end
    local a, b = s, ""
    if measure(s, f) > maxw then
        a = ""
        local cut = 0
        for i = 1, #s do
            if string.sub(s, i, i) == " " then
                if measure(string.sub(s, 1, i - 1), f) <= maxw then
                    cut = i
                else
                    break
                end
            end
        end
        if cut > 0 then
            a, b = string.sub(s, 1, cut - 1), fit(string.sub(s, cut + 1), f, maxw)
        else
            a = fit(s, f, maxw)
        end
    end
    if wrap_count > 50 then
        wrap_cache, wrap_count = {}, 0
    end
    wrap_cache[key] = { a, b }
    wrap_count += 1
    return a, b
end

-- Filled triangle from 1px lines, pointing right (or left).
local function tri(x: number, y: number, w: number, h: number, c: { number }, left: boolean?)
    for i = 0, math.floor(h) do
        local len = w * (1 - math.abs(i - h / 2) / (h / 2))
        if left then
            line(x + w - len, y + i, x + w, y + i, c, 1.5)
        else
            line(x, y + i, x + len, y + i, c, 1.5)
        end
    end
end

local function icon_play(cx: number, cy: number, s: number, c: { number })
    tri(cx - s * 0.32, cy - s / 2, s * 0.85, s, c)
end

local function icon_pause(cx: number, cy: number, s: number, c: { number })
    rect(cx - s * 0.38, cy - s / 2, s * 0.26, s, c, 1)
    rect(cx + s * 0.12, cy - s / 2, s * 0.26, s, c, 1)
end

local function icon_skip(cx: number, cy: number, s: number, c: { number }, back: boolean)
    if back then
        rect(cx - s / 2, cy - s / 2, s * 0.14, s, c, 1)
        tri(cx - s * 0.36, cy - s / 2, s * 0.86, s, c, true)
    else
        tri(cx - s / 2, cy - s / 2, s * 0.86, s, c)
        rect(cx + s * 0.36, cy - s / 2, s * 0.14, s, c, 1)
    end
end

local function icon_shuffle(cx: number, cy: number, s: number, c: { number })
    local h = s * 0.35
    line(cx - s / 2, cy - h, cx + s / 2, cy + h, c, 2)
    line(cx - s / 2, cy + h, cx + s / 2, cy - h, c, 2)
    local ex, a = cx + s / 2, s * 0.22
    line(ex, cy - h, ex - a, cy - h, c, 2)
    line(ex, cy - h, ex, cy - h + a, c, 2)
    line(ex, cy + h, ex - a, cy + h, c, 2)
    line(ex, cy + h, ex, cy + h - a, c, 2)
end

local function icon_library(cx: number, cy: number, s: number, c: { number })
    rect(cx - s / 2, cy - s / 2, s * 0.16, s, c, 1)
    rect(cx - s * 0.16, cy - s / 2, s * 0.16, s, c, 1)
    line(cx + s * 0.12, cy - s / 2 + 1, cx + s / 2, cy + s / 2, c, s * 0.16)
end

-- The settings gear: eight teeth around a ring.
local GEAR_DIR: { { number } } = {}
for i = 0, 7 do
    GEAR_DIR[i + 1] = { math.cos(i * math.pi / 4), math.sin(i * math.pi / 4) }
end
local function icon_gear(cx: number, cy: number, s: number, c: { number })
    local r = s * 0.30
    for _, d in ipairs(GEAR_DIR) do
        line(cx + d[1] * r, cy + d[2] * r, cx + d[1] * s * 0.5, cy + d[2] * s * 0.5, c, s * 0.17)
    end
    outline(cx - r, cy - r, 2 * r, 2 * r, c[1], c[2], c[3], c[4], r, s * 0.15)
end

local function mmss(ms: number): string
    local sec = math.max(0, math.floor(ms / 1000))
    return string.format("%d:%02d", sec // 60, sec % 60)
end

-- ---------------------------------------------------------------- screens --

local function draw_player(X: number, Y: number, W: number, H: number)
    local pad = W * 0.07
    local f_title, f_body, f_small, f_smallb = F.title, F.body, F.small, F.smallb

    -- soft green glow at the top, like Spotify's colour wash
    for i = 1, 10 do
        rect(X, Y + (i - 1) * H * 0.05, W, H * 0.05, GLOW[i])
    end

    -- top bar
    line(X + pad, Y + 16, X + pad + 7, Y + 23, WHITE, 2)
    line(X + pad + 7, Y + 23, X + pad + 14, Y + 16, WHITE, 2)
    text(X + W / 2, Y + 8, L("LECTURE EN COURS", "NOW PLAYING"), GREY, f_smallb, 1)
    text(X + W / 2, Y + 8 + H * 0.03, if st.routed then L("Son du jeu", "Game sound") else L("Aucun son", "No sound"),
        WHITE, f_small, 1)
    -- settings gear, top right
    local gx, gy, gs = X + W - pad - 12, Y + 30, W * 0.06
    icon_gear(gx, gy, gs, if focus == 6 then GREEN else WHITE)
    if focus == 6 then
        local gr = gs * 0.85
        outline(gx - gr, gy - gr, 2 * gr, 2 * gr, GREEN[1], GREEN[2], GREEN[3], 1, gr, 2)
    end

    -- cover
    local cs = math.min(W - 2 * pad, H * 0.50)
    local cx0, cy0 = X + (W - cs) / 2, Y + H * 0.10
    if st.cover == "" or not image(st.cover, cx0, cy0, cs, cs, 1) then
        rect(cx0, cy0, cs, cs, CARD, 6)
        image(LOGO, cx0 + cs * 0.32, cy0 + cs * 0.32, cs * 0.36, cs * 0.36, 0.9)
    end

    -- title, artist
    local tx, tw = X + pad, W - 2 * pad
    local ty = cy0 + cs + H * 0.03
    local title = if not st.spotify then L("Lance Spotify sur ton PC", "Open Spotify on your PC")
        elseif st.title ~= "" then st.title
        else L("Rien en lecture", "Nothing playing")
    text(tx, ty, fit(title, f_title, tw), WHITE, f_title)
    text(tx, ty + H * 0.052, fit(st.artist, f_body, tw), GREY, f_body)

    -- progress
    local py = ty + H * 0.11
    local pos = st.progress_ms + (if st.playing then (clock - st_at) * 1000 else 0)
    local dur = st.duration_ms
    local frac = if dur > 0 then math.clamp(pos / dur, 0, 1) else 0
    frac = math.floor(frac * tw + 0.5) / tw -- whole pixels: the picture changes about once a second
    rect(tx, py, tw, 4, DIM, 2)
    rect(tx, py, tw * frac, 4, WHITE, 2)
    rect(tx + tw * frac - 6, py - 4, 12, 12, WHITE, 6)
    text(tx, py + 10, mmss(math.min(pos, dur)), GREY, f_small)
    text(tx + tw, py + 10, mmss(dur), GREY, f_small, 2)

    -- controls
    local cy = py + H * 0.105
    local R = W * 0.095
    local s = R * 0.62
    local x1, x2, x3, x4, x5 = tx + tw * BUTTON_X[1], tx + tw * BUTTON_X[2], tx + tw * BUTTON_X[3],
        tx + tw * BUTTON_X[4], tx + tw * BUTTON_X[5]
    icon_shuffle(x1, cy, s * 0.9, if st.shuffle then GREEN else WHITE)
    if st.shuffle then
        rect(x1 - 2, cy + s * 0.7, 4, 4, GREEN, 2)
    end
    icon_skip(x2, cy, s, WHITE, true)
    rect(x3 - R, cy - R, 2 * R, 2 * R, WHITE, R)
    if st.playing then
        icon_pause(x3, cy, R * 0.8, BLACK)
    else
        icon_play(x3, cy, R * 0.8, BLACK)
    end
    icon_skip(x4, cy, s, WHITE, false)
    icon_library(x5, cy, s * 0.9, WHITE)
    if focus <= 5 then
        local fx = tx + tw * BUTTON_X[focus]
        local fr = if focus == 3 then R + 5 else s * 0.95
        outline(fx - fr, cy - fr, 2 * fr, 2 * fr, GREEN[1], GREEN[2], GREEN[3], 1, fr, 2)
    end

    -- volume, shown for a moment after a change
    if vol_left > 0 and st.volume >= 0 then
        local vh = H * 0.30
        local vx, vy = X + W - 14, Y + H * 0.14
        rect(vx, vy, 5, vh, DIM, 2)
        rect(vx, vy + vh * (1 - st.volume / 100), 5, vh * st.volume / 100, GREEN, 2)
        text(vx + 2, vy + vh + 6, tostring(st.volume), WHITE, f_small, 1)
    end

    -- where the sound goes
    local by = Y + H - H * 0.055
    if st.routed then
        rect(tx, by + 4, 8, 8, GREEN, 4)
        text(tx + 14, by, fit(L("Son dans tes écouteurs / la radio", "Sound in your earbuds / car radio"), f_small,
            tw - 14), GREEN, f_small)
    elseif st.radio_mod then
        text(tx, by, fit(L("Mets tes écouteurs : radio > Spotify", "To play: earbuds or car radio on Spotify"), f_small,
            tw), GREY, f_small)
    else
        text(tx, by, fit(L("vi_radio.asi manquant", "vi_radio.asi missing"), f_small, tw), GREY, f_small)
    end
end

local function draw_list(X: number, Y: number, W: number, H: number, heading: string, items: { any },
    sel: number, kind: string)
    local pad = W * 0.06
    local f_title, f_row, f_sub = F.title, F.row, F.small
    text(X + pad, Y + 14, fit(heading, f_title, W - 2 * pad), WHITE, f_title)

    local rh = H * 0.088
    local top = Y + H * 0.12
    local n = math.max(1, math.floor((H * 0.83) / rh))
    local first = math.clamp(sel - n + 1, 1, math.max(1, #items - n + 1))
    if sel < first then
        first = sel
    end
    for i = first, math.min(#items, first + n - 1) do
        local it = items[i]
        local y = top + (i - first) * rh
        if i == sel then
            rect(X + 6, y, W - 12, rh - 4, SEL, 6)
        end
        local th = rh - 12
        local tx = X + pad + th + 10
        if kind == "library" then
            if it.search then -- magnifier
                rect(X + pad, y + 4, th, th, CARD, 3)
                local r = th * 0.22
                outline(X + pad + th * 0.42 - r, y + 4 + th * 0.42 - r, 2 * r, 2 * r,
                    1, 1, 1, 1, r, 2)
                line(X + pad + th * 0.42 + r * 0.7, y + 4 + th * 0.42 + r * 0.7, X + pad + th * 0.76, y + 4 + th * 0.76, WHITE, 2.5)
            elseif it.uri == "liked" then
                rect(X + pad, y + 4, th, th, LIKED, 3)
                text(X + pad + th / 2, y + 4 + th * 0.22, "<3", WHITE, f_row, 1)
            else
                rect(X + pad, y + 4, th, th, CARD, 3)
                image(LOGO, X + pad + th * 0.25, y + 4 + th * 0.25, th * 0.5, th * 0.5, 0.6)
            end
        elseif it.play_all then
            rect(X + pad, y + 4, th, th, GREEN, th / 2)
            icon_play(X + pad + th / 2 + 2, y + 4 + th / 2, th * 0.45, BLACK)
        elseif kind == "results" then
            rect(X + pad, y + 4, th, th, CARD, 3)
            image(LOGO, X + pad + th * 0.25, y + 4 + th * 0.25, th * 0.5, th * 0.5, 0.6)
        else
            text(X + pad + th / 2, y + rh * 0.28, tostring(i - 1), GREY, f_sub, 1)
        end
        local playing_now = kind ~= "library" and it.name == st.title and st.title ~= ""
        local name_col = if playing_now or it.play_all then GREEN else WHITE
        local name, sub = it.name, it.sub
        if it.search then
            name, sub = L("Rechercher", "Search"), L("Un titre, un artiste", "A song, an artist")
        elseif it.play_all then
            name = L("Tout lire", "Play all")
        elseif kind == "library" and it.uri == "liked" then
            name = L(it.name, "Liked Songs")
        end
        text(tx, y + rh * 0.12, fit(name, f_row, X + W - pad - tx), name_col, f_row)
        if sub ~= nil and sub ~= "" then
            text(tx, y + rh * 0.48, fit(sub, f_sub, X + W - pad - tx), GREY, f_sub)
        end
    end
    if #items == 0 then
        text(X + W / 2, top + 20, if loading then L("Chargement...", "Loading...") else L("Rien ici", "Nothing here"), GREY, f_sub, 1)
    end
end

local function draw_search(X: number, Y: number, W: number, H: number)
    local pad = W * 0.06
    text(X + pad, Y + 14, L("Rechercher", "Search"), WHITE, F.title)

    -- the text field
    local fy, fh = Y + H * 0.12, H * 0.075
    rect(X + pad, fy, W - 2 * pad, fh, WHITE, 5)
    local shown = if query == "" then L("Titre, artiste...", "Song, artist...") else fit(query, F.body, W - 2 * pad - 24)
    text(X + pad + 10, fy + fh * 0.2, shown, if query == "" then GREY else BLACK, F.body)
    if query ~= "" and clock % 1 < 0.5 then -- blinking caret
        local cw = measure(shown, F.body)
        rect(X + pad + 12 + cw, fy + fh * 0.2, 2, fh * 0.6, BLACK)
    end

    -- on-screen keyboard (gamepad); a real keyboard types straight into the field
    local kw = (W - 2 * pad) / 10
    local kh = kw * 1.05
    local top = fy + fh + H * 0.04
    for r = 1, #KEYS do
        local row = KEYS[r]
        for c = 1, #row do
            local k = row[c]
            local x, y = X + pad + (c - 1) * kw, top + (r - 1) * kh
            local w = if k == "OK" then kw * 2 else kw
            local sel = r == ky and c == kx
            rect(x + 2, y + 2, w - 4, kh - 4, if k == "OK" then GREEN elseif sel then WHITE else CARD, 4)
            local col = if k == "OK" or sel then BLACK else WHITE
            text(x + w / 2, y + kh * 0.22, if k == "esp" then L("esp", "spc") else k, col, F.small, 1)
            if sel and k == "OK" then
                outline(x + 1, y + 1, w - 2, kh - 2, 1, 1, 1, 1, 4, 2)
            end
        end
    end
    local hy = top + #KEYS * kh + 8
    text(X + W / 2, hy, L("A taper  X effacer  Y chercher  B retour", "A type  X erase  Y search  B back"), GREY, F.small, 1)
end

local function draw_login(X: number, Y: number, W: number, H: number)
    local f_title, f_body = F.title, F.small
    local s = W * 0.38
    image(LOGO, X + (W - s) / 2, Y + H * 0.12, s, s, 1)
    text(X + W / 2, Y + H * 0.12 + s + 20, L("Ta bibliothèque", "Your Library"), WHITE, f_title, 1)
    text(X + W / 2, Y + H * 0.12 + s + 20 + H * 0.06, L("Une seule fois : relie ton compte", "Once only: link your account"), GREY, f_body, 1)
    text(X + W / 2, Y + H * 0.12 + s + 20 + H * 0.10, L("pour tes playlists et le volume", "for your playlists and the volume"), GREY, f_body, 1)
    local bw, bh = W * 0.62, H * 0.075
    local bx, by = X + (W - bw) / 2, Y + H * 0.72
    rect(bx, by, bw, bh, GREEN, bh / 2)
    text(X + W / 2, by + bh * 0.22, L("Se connecter", "Sign in"), BLACK, f_body, 1)
    text(X + W / 2, by + bh + 14, L("S'ouvre dans ton navigateur (Alt+Tab)", "Opens in your browser (Alt+Tab)"), GREY, f_body, 1)
end

-- Settings: one row each. To add one later: a label, its value as shown, and what ← → / A do.
local set_sel = 1
local SETTINGS: { any } = {
    {
        label = function(): string
            return L("Langue", "Language")
        end,
        value = function(): string
            return if lang == "fr" then "Français" elseif lang == "en" then "English" else "Português (Brasil)"
        end,
        change = function(_dir: number)
            set_lang(if lang == "pt-BR" then "en" elseif lang == "en" then "fr" else "pt-BR")
        end,
    },
    {
        label = function(): string
            return L("Bloquer les touches du jeu", "Keep keys from the game")
        end,
        value = function(): string
            return if block_keys then L("Oui", "On") else L("Non", "Off")
        end,
        change = function(_dir: number)
            block_keys = not block_keys
            pcall(function()
                vise.storage.set("block_keys", block_keys)
            end)
        end,
    },
}

local function draw_settings(X: number, Y: number, W: number, H: number)
    local pad = W * 0.06
    text(X + pad, Y + 14, L("Paramètres", "Settings"), WHITE, F.title)
    local rh = H * 0.088
    local top = Y + H * 0.12
    for i, it in ipairs(SETTINGS) do
        local y = top + (i - 1) * rh
        if i == set_sel then
            rect(X + 6, y, W - 12, rh - 4, SEL, 6)
        end
        text(X + pad, y + rh * 0.24, it.label(), WHITE, F.row)
        local v = it.value()
        local right = X + W - pad
        tri(right - 12, y + rh * 0.32, 10, rh * 0.3, if i == set_sel then GREEN else GREY)
        text(right - 22, y + rh * 0.24, v, GREEN, F.row, 2)
        local vw = measure(v, F.row)
        tri(right - 34 - vw - 10, y + rh * 0.32, 10, rh * 0.3, if i == set_sel then GREEN else GREY, true)
    end
    text(X + W / 2, Y + H - H * 0.13, L("A : changer    B : retour", "A: change    B: back"), GREY, F.small, 1)
    text(X + W / 2, Y + H - H * 0.08, "Spotify APP MOD " .. VERSION, DIM, F.small, 1)
end

-- ---------------------------------------------------------------- events --

vise.events.on("spotify:state", function(p: any)
    local old_volume = st.volume
    st = p
    st.title = p.title or ""
    st.artist = p.artist or ""
    st.cover = p.cover or ""
    st.progress_ms = p.progress_ms or 0
    st.duration_ms = p.duration_ms or 0
    -- the volume only comes with a full state (app opened): keep the last one known
    st.volume = if type(p.volume) == "number" then p.volume else (old_volume or -1)
    st_at = clock
    if screen == "login" and p.logged_in then -- account just linked: straight to the library
        loading = true
        library = {}
        screen = "library"
        cmd("playlists")
    end
end)

vise.events.on("spotify:error", function(p: any)
    local msg = tostring(p and p.message or "erreur")
    vise.log("spotify_phone: " .. msg)
    loading = false
    say(bridge_text(msg))
end)

vise.events.on("spotify:list", function(p: any)
    loading = false
    if p.kind == "playlists" then
        library = { SEARCH_ROW }
        for _, it in ipairs(p.items or {}) do
            table.insert(library, it)
        end
        -- a late answer (the library opened twice) must not pull the player out of the search or the player
        if screen == "library" then lib_sel = 1 else lib_sel = math.min(lib_sel, #library) end
    elseif p.kind == "search" then
        results = p.items or {}
        res_sel = 1
        screen = "results"
    else
        tracks = { { name = "Tout lire", sub = "", play_all = true } }
        for _, it in ipairs(p.items or {}) do
            table.insert(tracks, it)
        end
        tracks_sel = 1
        screen = "tracks"
    end
end)

-- ---------------------------------------------------------------- input --

-- VISE's vise-mnk plugin plays the keyboard as a gamepad (X is X, Enter is A...): each key would
-- count twice, and typing an x would erase. While a key is down, and just after, the pad is not
-- listened to. A real gamepad never notices.
local keyboard_at = -1.0
local function watch_keyboard()
    local down = vise.input.is_key_down
    for vk = 0x30, 0x5A do -- digits, letters
        if down(vk) then keyboard_at = clock return end
    end
    for _, vk in ipairs({ 0x08, 0x09, 0x0D, 0x10, 0x11, 0x12, 0x1B, 0x20, 0x25, 0x26, 0x27, 0x28 }) do
        if down(vk) then keyboard_at = clock return end
    end
end
local function pad_pressed(button: string): boolean
    return vise.input.pad_just_pressed(button) and clock - keyboard_at > 0.15
end

local function pressed(key: string, pad: string): boolean
    return vise.input.just_pressed(key) or pad_pressed(pad)
end

-- The .asi keeps pad buttons from the game by filtering XInput only. VODKA reads PlayStation pads
-- (DualSense, DualShock 4) with its own HID reader, and any pad when it uses SDL3: the game then
-- sees B too and leaves the page we cover. VISE's virtual pad (vise-mnk, the keyboard) is not one.
local function pad_filtered(): boolean
    local ok, kind, backend, name = pcall(function()
        local input = vise.input
        return input.pad_type(), input.pad_backend(), input.pad_name()
    end)
    if not ok then
        return true -- older VISE: as before
    end
    if kind == "dualsense" or kind == "dualshock" then
        return false
    end
    if name == "VISE Virtual Controller" then
        return true
    end
    return backend == nil or backend == "" or backend == "xinput" or backend == "none"
end

-- The 3D phone: the .asi (src/phone) puts our picture on it and keeps keys from the game.
-- We send the shapes when they change, and a sign of life twice a second; it answers `live`
-- (our picture is on the phone) and `back` (the game itself saw a Back since we opened: it
-- left the page we cover).
local live = false
local kept_keys, kept_pads = true, true -- false: this launcher's input cannot be filtered
local phone_open, phone_shut = false, 0.0
local opened_at = 0.0
-- Back from the native page: the game takes a moment to slide it away. Our picture stays on it
-- that long, or the stock page (Météo) shows. Seconds left, 0 = not closing.
local PAGE_SHUT_S = 1.0
local closing = 0.0
local hello_at = 0.0
local fonts_known = false
local on_air = false -- the .asi was told the app is open
local sent, sent_keys = "", -1
local paint_at, keep_at = 0.0, 0.0

local KEY_BACK, KEY_TYPING, KEY_NAV = 1, 2, 4

local function to_phone(p: { [string]: any })
    vise.events.emit("spotify:screen", p)
end

-- Over a page of the phone, or over its home screen.
local function wants_phone(): boolean
    return native_page or phone_open
end

-- VISE's overlay takes over when the phone is closed, or its screen is not found in time.
local function use_overlay(): boolean
    return not wants_phone() or (not live and clock - opened_at > 0.7)
end

local function open_app()
    visible = true
    closing = 0.0
    native_page = false
    screen = "player"
    focus = 3
    opened_at = clock
    poll_left = POLL_SECONDS
    cmd("state", { full = true }) -- full: also the volume (one Web API call per opening)
end

local function close_now()
    visible = false
    native_page = false
    screen = "player"
    closing = 0.0
end

local function close_app()
    if visible and native_page and phone_open then
        if closing <= 0 then
            closing = PAGE_SHUT_S
        end
        return
    end
    close_now()
end

vise.events.on("spotify:glass", function(p: any)
    if type(p) ~= "table" then
        return
    end
    if type(p.fonts) == "table" then
        for name, bold in pairs({ regular = false, bold = true }) do
            for _, part in ipairs(p.fonts[name] or {}) do
                for code, width in string.gmatch(part, "(%d+):(%d+)") do
                    letter_widths[bold][tonumber(code) :: number] = tonumber(width) :: number
                end
            end
        end
        fonts_known = true
        fit_cache = {}
        return
    end
    live = p.live == true
    kept_keys = block_keys and p.keys ~= false
    kept_pads = block_keys and p.pads ~= false and pad_filtered()
    if visible and native_page and (p.back or 0) > 0 then
        close_app() -- a press too short for this script, not for the game
    end
end)

-- Keys the game must not see now.
local function keys_to_keep(): number
    if not block_keys or closing > 0 then
        return 0 -- the game's home is coming back: everything is for it
    end
    local k = if screen == "player" then 0 else KEY_BACK
    if screen == "search" then
        k += KEY_TYPING
    end
    if phone_open and not native_page then
        k = KEY_BACK + KEY_NAV + (if k >= KEY_TYPING then KEY_TYPING else 0) -- the home screen is under us
    end
    return k
end

-- From the phone tile: the game has opened a real app page, which we cover.
local function open_from_tile()
    open_app()
    native_page = NATIVE_PAGE_APP ~= 0
end

local function type_char(ch: string)
    if #query < MAX_QUERY then
        query ..= ch
    end
end

local function submit_search()
    local q = string.gsub(query, "^%s+", "")
    if q ~= "" then
        results = {}
        res_sel = 1
        loading = true
        screen = "results"
        cmd("search", { q = q })
    end
end

-- Search field: a real keyboard types straight in (letters, digits, space),
-- a gamepad uses the on-screen keyboard. Keys are only polled on this screen.
local function handle_search(up: boolean, down: boolean, left: boolean, right: boolean)
    local input = vise.input
    for vk = 0x41, 0x5A do -- A..Z
        if input.just_pressed(vk) then type_char(string.char(vk + 32)) end
    end
    for vk = 0x30, 0x39 do -- 0..9
        if input.just_pressed(vk) then type_char(string.char(vk)) end
    end
    for vk = 0x60, 0x69 do -- numpad 0..9
        if input.just_pressed(vk) then type_char(string.char(vk - 0x30)) end
    end
    if input.just_pressed("SPACE") then type_char(" ") end
    if input.just_pressed("ESCAPE") then -- cancel the search, keep what was typed
        screen = "library"
        return
    end
    if input.just_pressed("BACKSPACE") then
        if query == "" then screen = "library" else query = string.sub(query, 1, -2) end
        return
    end
    if input.just_pressed("ENTER") then
        submit_search()
        return
    end

    if up then ky = math.max(1, ky - 1) end
    if down then ky = math.min(#KEYS, ky + 1) end
    if left then kx = math.max(1, kx - 1) end
    if right then kx = kx + 1 end
    kx = math.min(kx, #KEYS[ky])
    if pad_pressed("A") then
        local k = KEYS[ky][kx]
        if k == "OK" then
            submit_search()
        elseif k == "<-" then
            query = string.sub(query, 1, -2)
        else
            type_char(if k == "esp" then " " else k)
        end
    end
    if pad_pressed("X") then query = string.sub(query, 1, -2) end
    if pad_pressed("Y") then submit_search() end
    if pad_pressed("B") then screen = "library" end
end

local function handle_input()
    local up, down = pressed("UP", "DPAD_UP"), pressed("DOWN", "DPAD_DOWN")
    local left, right = pressed("LEFT", "DPAD_LEFT"), pressed("RIGHT", "DPAD_RIGHT")

    -- Over a native page, on the player the game gets B/Backspace and goes back to
    -- the home: the app closes with it. On our other screens the game does not see
    -- B, Backspace or Escape (keys_to_keep), so they go back inside the app; where they
    -- cannot be kept from the game, it left its page all the same: the app closes too.
    if native_page and ((vise.input.just_pressed("BACKSPACE") and (screen == "player" or not kept_keys))
        or (pad_pressed("B") and (screen == "player" or not kept_pads))) then
        close_app()
        return
    end

    if screen == "search" then
        handle_search(up, down, left, right)
        return
    end
    local ok, back = pressed("ENTER", "A"), pressed("BACKSPACE", "B") or vise.input.just_pressed("ESCAPE")

    if screen == "settings" then
        if up then set_sel = math.max(1, set_sel - 1) end
        if down then set_sel = math.min(#SETTINGS, set_sel + 1) end
        local it = SETTINGS[set_sel]
        if it ~= nil and (ok or left or right) then
            it.change(if left then -1 else 1)
        end
        if back then
            screen = "player"
            focus = 6
        end
        return
    end

    if screen == "results" then
        if up then res_sel = math.max(1, res_sel - 1) end
        if down then res_sel = math.min(#results, res_sel + 1) end
        if ok and results[res_sel] ~= nil then
            local it = results[res_sel]
            cmd("play", { context = it.context, uri = it.uri })
            screen = "player"
            focus = 3
        end
        if back then screen = "search" end
        return
    end

    if screen == "login" then
        if ok then
            cmd("login")
            say(L("Connecte-toi dans le navigateur (Alt+Tab)", "Sign in in your browser (Alt+Tab)"))
        elseif back then
            screen = "player"
        end
        return
    end

    if screen == "player" then
        if left then focus = math.max(1, focus - 1) end
        if right then focus = math.min(6, focus + 1) end
        if up or down then
            if st.volume >= 0 then
                st.volume = math.clamp(st.volume + (if up then 10 else -10), 0, 100)
                vol_left = 2.0
                cmd("volume", { percent = st.volume })
            elseif not st.logged_in then
                say(L("Volume : relie ton compte (Bibliothèque)", "Volume: link your account (Library)"))
            end
        end
        if ok then
            if focus == 1 then
                st.shuffle = not st.shuffle
                cmd("shuffle")
            elseif focus == 2 then
                cmd("prev")
            elseif focus == 3 then
                if st.playing or st.routed then
                    st.playing = not st.playing -- feels instant; the next state confirms
                end
                cmd("toggle")
            elseif focus == 4 then
                cmd("next")
            elseif focus == 6 then
                screen = "settings"
                set_sel = 1
            elseif not st.logged_in then
                screen = "login"
            else
                loading = true
                library = {}
                screen = "library"
                cmd("playlists")
            end
        end
        if back then
            visible = false
        end
    elseif screen == "library" then
        if up then lib_sel = math.max(1, lib_sel - 1) end
        if down then lib_sel = math.min(#library, lib_sel + 1) end
        if ok and library[lib_sel] ~= nil and library[lib_sel].search then
            screen = "search"
            kx, ky = 1, 1
        elseif ok and library[lib_sel] ~= nil then
            local it = library[lib_sel]
            tracks_ctx = it.uri
            tracks_name = it.name
            tracks = {}
            loading = true
            screen = "tracks"
            cmd("tracks", { context = it.uri })
        end
        if back then screen = "player" end
    else
        if up then tracks_sel = math.max(1, tracks_sel - 1) end
        if down then tracks_sel = math.min(#tracks, tracks_sel + 1) end
        if ok and tracks[tracks_sel] ~= nil then
            local it = tracks[tracks_sel]
            cmd("play", { context = tracks_ctx, uri = if it.play_all then nil else it.uri })
            screen = "player"
            focus = 3
        end
        if back then screen = "library" end
    end
end

-- ---------------------------------------------------------------- loop --

local tile_id: number? = nil
local tile_icon: any = nil
local tile_at = 0.0
local tile_said = ""

-- Our tile on the phone's home: VISE's own phone functions, asked again every 15 s until they
-- are ready. With a stock page's id (4th argument) the game opens that real page under us.
local function add_tile()
    local gameui = vise.gameui
    if tile_id ~= nil or clock < tile_at or type(gameui) ~= "table" or not gameui.available()
        or type(gameui.phone) ~= "table" or type(gameui.phone.app_add) ~= "function" then
        return
    end
    tile_at = clock + 15
    local id: any, why: any = nil, "?"
    if tile_icon == nil then
        local key, err = gameui.picture_load(LOGO, "spotify_phone")
        tile_icon = if key == false then nil else key
        why = err
    end
    local page = 0
    if tile_icon ~= nil then
        for _, stock in ipairs({ NATIVE_PAGE_APP }) do
            id, why = gameui.phone.app_add("spotify_phone", "Spotify", tile_icon, stock)
            if type(id) == "number" then
                page = stock
                break
            end
            vise.log(string.format("spotify_phone: page native 0x%08X refusée (%s)", stock, tostring(why)))
        end
        if type(id) ~= "number" then -- a plain tile: the app then lies over the home screen
            id, why = gameui.phone.app_add("spotify_phone", "Spotify", tile_icon)
        end
    end
    local said: string
    if type(id) == "number" then
        tile_id = id
        NATIVE_PAGE_APP = page
        said = "ajoutée" .. (if page ~= 0 then string.format(" (page native 0x%08X)", page) else "")
    else
        said = "refusée: " .. tostring(why)
    end
    if said ~= tile_said then
        tile_said = said
        vise.log("spotify_phone: tuile téléphone " .. said)
    end
end

-- What is on the phone or on the overlay, at any size.
local function draw_app(X: number, Y: number, W: number, H: number, round: number)
    fonts_for(H)
    rect(X, Y, W, H, BG, round)
    if screen == "login" then
        draw_login(X, Y, W, H)
    elseif screen == "player" then
        draw_player(X, Y, W, H)
    elseif screen == "library" then
        draw_list(X, Y, W, H, L("Ta bibliothèque", "Your Library"), library, lib_sel, "library")
    elseif screen == "settings" then
        draw_settings(X, Y, W, H)
    elseif screen == "search" then
        draw_search(X, Y, W, H)
    elseif screen == "results" then
        draw_list(X, Y, W, H, "« " .. query .. " »", results, res_sel, "results")
    else
        draw_list(X, Y, W, H, tracks_name, tracks, tracks_sel, "tracks")
    end
    if toast_left > 0 then
        local f = F.small
        local l1, l2 = wrap2(toast, f, W - 40)
        local lh = H * 0.032
        local th = H * 0.07 + (if l2 ~= "" then lh else 0)
        local ty = Y + H - th - 10
        rect(X + 10, ty, W - 20, th, TOAST_BG, 8)
        text(X + 20, ty + H * 0.07 * 0.28, l1, WHITE, f)
        if l2 ~= "" then
            text(X + 20, ty + H * 0.07 * 0.28 + lh, l2, WHITE, f)
        end
    end
end

-- Sends the app to the 3D phone: the shapes when they changed (looked at 20 times a second), else
-- a sign of life. VISE takes 4 KB a string, 32 KB an event: a screen is 2 to 6 KB.
local function update_phone()
    if not fonts_known and clock >= hello_at then
        hello_at = clock + 2
        to_phone({ hello = true })
    end
    if not visible then
        if on_air then
            on_air, live, sent, sent_keys = false, false, "", -1
            to_phone({ off = true })
        end
        return
    end
    local keys = keys_to_keep()
    if fonts_known and wants_phone() and clock >= paint_at then
        paint_at = clock + 0.05
        local shapes: { string } = {}
        rec = shapes
        draw_app(0, 0, PHONE_W, PHONE_H, 0)
        rec = nil
        local parts, part, size = {}, {}, 0
        for _, s in ipairs(shapes) do
            if size + #s + 1 > 3900 then
                table.insert(parts, table.concat(part, "\n"))
                part, size = {}, 0
            end
            table.insert(part, s)
            size += #s + 1
        end
        table.insert(parts, table.concat(part, "\n"))
        local all = table.concat(parts, "\n")
        if all ~= sent and #all < 28000 then
            sent, sent_keys, on_air = all, keys, true
            keep_at = clock + 0.4
            to_phone({ draw = parts, keys = keys })
            return
        end
    end
    if keys ~= sent_keys or clock >= keep_at then
        sent_keys, on_air = keys, true
        keep_at = clock + 0.4
        if not wants_phone() then
            sent = ""
        end
        to_phone({ keep = true, keys = keys, phone = wants_phone() })
    end
end

vise.on_tick(function(dt: number)
    clock += dt
    rec = nil
    toast_left = math.max(0, toast_left - dt)
    vol_left = math.max(0, vol_left - dt)
    add_tile()

    local gameui = vise.gameui
    local phone = if type(gameui) == "table" and type(gameui.phone) == "table" then gameui.phone else nil
    if tile_id ~= nil and phone ~= nil and phone.app_poll(tile_id) == tile_id then
        open_from_tile()
    end

    if vise.input.just_pressed(HOTKEY) then
        if visible then
            close_now()
        else
            open_app()
        end
    end

    -- Closing the game phone closes the app too. Going from the home to an app page can look
    -- like a closed phone for a few frames: only a quarter of a second counts.
    if phone ~= nil then
        if phone.is_open() == true then
            phone_open, phone_shut = true, 0
        elseif phone_open then
            phone_shut += dt
            if phone_shut > 0.25 then
                phone_open = false
                if visible then
                    close_app()
                end
            end
        end
    end

    if closing > 0 then
        closing -= dt
        if closing <= 0 then
            close_now()
        end
    end
    if visible and closing <= 0 then
        watch_keyboard()
        handle_input()
    end
    update_phone()
    if visible then
        poll_left -= dt
        if poll_left <= 0 then
            poll_left = POLL_SECONDS
            cmd("state")
        end
    end
end)

-- The overlay: the phone's place on a 16:9 screen (measured in game, phone held in hand).
vise.ui.on_hud(function()
    if not visible or not use_overlay() then
        return
    end
    local vw, vh = vise.ui.viewport_size()
    if vw <= 0 or vh <= 0 then
        return
    end
    local X, Y, W, H = vw * 0.381, vh * 0.180, vw * 0.188, vh * 0.632
    vise.ui.push_clip_rect(X, Y, W, H)
    draw_app(X, Y, W, H, 14)
    vise.ui.pop_clip_rect()
end)

vise.on_unload(function()
    if on_air then
        to_phone({ off = true })
    end
    local gameui = vise.gameui
    if tile_id ~= nil and type(gameui) == "table" and type(gameui.phone) == "table" then
        gameui.phone.app_remove(tile_id)
    end
end)
