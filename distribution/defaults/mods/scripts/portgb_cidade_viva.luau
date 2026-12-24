-- Cidade Viva. Interações ocasionais com pedestres e motoristas ambientes.
-- Inspiração: Lively NPCs, mirrox1337, MIT. A licença acompanha o código-fonte.
local settings = require("portgb_mod_settings")["cidade-viva"]
local elapsed, clock, cleanup, sector = 0, 0, 0, 0
local seen = {}
local offsets = {{10,0},{7,7},{0,10},{-7,7},{-10,0},{-7,-7},{0,-10},{7,-7}}

local function call(name, signature, ...)
    local ok, a, b, c = pcall(vise.native.call, name, signature, ...)
    if ok then return a, b, c end
end

local function valid(p)
    return type(p) == "string" and #p == 16 and vise.native.handle_valid(p)
        and call("ENTITY::DOES_ENTITY_EXIST", "h->b", p) == true
        and call("ENTITY::IS_ENTITY_DEAD", "h->b", p) ~= true
end

local function ambient(p, me)
    if not valid(p) or p == me then return false end
    if call("PED::IS_PED_HUMAN", "h->b", p) ~= true
        or call("PED::IS_PED_A_PLAYER", "h->b", p) == true
        or call("ENTITY::IS_ENTITY_A_MISSION_ENTITY", "h->b", p) == true
        or call("PED::IS_PED_FLEEING", "h->b", p) == true
        or call("PED::IS_PED_RAGDOLL", "h->b", p) == true
        or call("PED::IS_PED_IN_COMBAT", "h,h->b", p, me) == true then return false end
    local pop = call("ENTITY::GET_ENTITY_POPULATION_TYPE", "h->i32", p)
    return type(pop) == "number" and pop >= 1 and pop <= 5
end

local function nearby(x, y, z)
    local out = buffer.create(16)
    local found = call("PED::GET_CLOSEST_PED", "v3,f32,b,b,buf,b,b,b,b->b",
        x, y, z, 12.0, true, true, out, false, false, false, false)
    if found == true then return buffer.readstring(out, 0, 16) end
end

local function scan()
    if call("CAMERA::IS_SCREEN_FADED_OUT", "->b") == true
        or call("CUTSCENE::IS_CUTSCENE_ACTIVE", "->b") == true then return end
    local me = call("PLAYER::PLAYER_PED_ID", "->h")
    if not valid(me) then return end
    local x, y, z = call("ENTITY::GET_ENTITY_COORDS", "h,b->v3", me, true)
    if not x then return end
    -- Distribui as consultas em setores e limita o trabalho por intervalo.
    for _ = 1, 2 do
        sector = sector % #offsets + 1
        local o = offsets[sector]
        local p = nearby(x + o[1], y + o[2], z)
        if ambient(p, me) then
            local model = call("ENTITY::GET_ENTITY_MODEL", "h->u64", p)
            local prior = seen[p]
            if not prior or prior.model ~= model or prior.until_time <= clock then
                local riding = call("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", p, false, false, false)
                if riding == true and settings.drivers then
                    local car = call("PED::GET_VEHICLE_PED_IS_IN", "h,b->h", p, false)
                    if valid(car) and call("ENTITY::IS_ENTITY_A_MISSION_ENTITY", "h->b", car) ~= true
                        and call("VEHICLE::GET_PED_IN_VEHICLE_SEAT", "h,i32,b->h", car, -1, false) == p then
                        call("PED::SET_DRIVER_ABILITY", "h,f32->", p, 0.72 + math.random() * 0.12)
                        call("PED::SET_DRIVER_AGGRESSIVENESS", "h,f32->", p, 0.18 + math.random() * 0.12)
                        seen[p] = {model = model, until_time = clock + 180}
                    end
                elseif riding == false and settings.looks then
                    local los = call("ENTITY::HAS_ENTITY_CLEAR_LOS_TO_ENTITY", "h,h,i32->b", p, me, 17)
                    if los == true and math.random() < 0.12 then
                        call("TASK::TASK_LOOK_AT_ENTITY", "h,h,i32,i32,i32->", p, me, 1000, 0, 3)
                        seen[p] = {model = model, until_time = clock + 35}
                    else
                        seen[p] = {model = model, until_time = clock + 12}
                    end
                end
            end
        end
    end
end

vise.on_tick(function(dt)
    local step = type(dt) == "number" and math.max(0, math.min(dt, 0.1)) or 0.016
    clock += step
    elapsed += step
    cleanup += step
    if cleanup >= 60 then
        cleanup = 0
        for p, record in pairs(seen) do if record.until_time <= clock then seen[p] = nil end end
    end
    if elapsed < (settings.interval or 4) then return end
    elapsed = 0
    local ok, err = pcall(scan)
    if not ok then vise.log("Cidade Viva: " .. tostring(err)) end
end)
