-- Gerado pelo launcher PortGB.
local config = {["prone"]={["key"]=226},["cidade-viva"]={["interval"]=4,["drivers"]=true,["looks"]=true},["menu"]={["toggle"]=115,["gamepad"]=true,["haptics"]=true},["living-traffic"]={["enabled"]=true,["master"]=0.85,["cap"]=1.35,["hud"]=false,["audio"]=true}}
config.population = {crowd = 1, traffic = 1, parked = -1, interior = 1}
config.revision = 0
local links = {["portgb_mod_prone_key"]={"prone","key"},["portgb_mod_cidade_viva_interval"]={"cidade-viva","interval"},["portgb_mod_cidade_viva_drivers"]={"cidade-viva","drivers"},["portgb_mod_cidade_viva_looks"]={"cidade-viva","looks"},["portgb_mod_menu_toggle"]={"menu","toggle"},["portgb_mod_menu_gamepad"]={"menu","gamepad"},["portgb_mod_menu_haptics"]={"menu","haptics"},["portgb_mod_living_traffic_enabled"]={"living-traffic","enabled"},["portgb_mod_living_traffic_master"]={"living-traffic","master"},["portgb_mod_living_traffic_cap"]={"living-traffic","cap"},["portgb_mod_living_traffic_hud"]={"living-traffic","hud"},["portgb_mod_living_traffic_audio"]={"living-traffic","audio"}}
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
