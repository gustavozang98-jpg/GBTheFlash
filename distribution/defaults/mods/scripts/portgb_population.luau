-- Aplica a densidade de cenários internos no ciclo de scripts do jogo.
-- A criação dos NPCs continua sob controle do jogo.
local settings = require("portgb_mod_settings")
local warned = false

vise.on_tick(function()
    local density = (settings.population or {}).interior or 1
    if density >= 1 or not vise.native.available() then return end
    density = math.max(0, math.min(1, density))
    local ok = pcall(vise.native.call, "PED::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME",
        "f32,f32->", density, 1.0)
    if not ok and not warned then
        warned = true
        vise.log("PortGB: controle de cenários internos indisponível nesta versão.")
    end
end)
