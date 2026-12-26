-- Gerado pelo launcher PortGB.
local config = {["menu"]={["toggle"]=115,["gamepad"]=false,["haptics"]=false}}
config.population = {crowd = 1, traffic = 1, parked = -1, interior = 1}
config.revision = 0
local links = {["portgb_mod_menu_toggle"]={"menu","toggle"},["portgb_mod_menu_gamepad"]={"menu","gamepad"},["portgb_mod_menu_haptics"]={"menu","haptics"}}
if vise.events and vise.events.on then
    vise.events.on("portgb:mods:settings", function(values)
        if type(values) ~= "table" then return end
        local changed = false
        for name, link in pairs(links) do
            local value = values[name]
            if value ~= nil and config[link[1]][link[2]] ~= value then
                config[link[1]][link[2]] = value
                changed = true
            end
        end
        for name, field in pairs({crowd_density = "crowd", traffic_density = "traffic", parked_vehicle_density = "parked", interior_scenario_ped_density = "interior"}) do
            local value = values[name]
            if type(value) == "number" and config.population[field] ~= value then
                config.population[field] = value
                changed = true
            end
        end
        if changed then config.revision += 1 end
    end)
end
return config
