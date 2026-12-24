-- VISE 0.9.1 | NUMPAD1 alterna a posição. Z já está reservado nos controles do jogo.
local call = vise.native.call
local settings = require("portgb_mod_settings").prone
local owner
local function stance()
    local ok,p = pcall(call,"PLAYER::PLAYER_PED_ID","->h")
    if not ok or not vise.native.handle_valid(p) then return end
    local checked,riding = pcall(call,"PED::IS_PED_IN_ANY_VEHICLE","h,b,b,b->b",p,true,false,false)
    if not checked or riding then return end
    local read,m = pcall(call,"PED::_GET_PED_MODE","h->i32",p)
    if read then return p,m end
end
local function request(p,m,on)
    local ok,err = pcall(call,"PED::_SET_PED_MODE_TYPE","h,i32,b->",p,m,on)
    if not ok then vise.log("Prone toggle failed "..tostring(err)) end
    return ok
end
-- A menu frame refreshes the guard while VISE is visible.
local menuGrace = 0
local menuOK = vise.ui and vise.ui.on_menu and pcall(vise.ui.on_menu, function() menuGrace = 0.2 end)
if not menuOK then vise.log("ProneLab 1.5 menu guard unavailable") end
local ready = false
local padError = false

local function allowed()
    local input = vise.input
    if menuGrace > 0 or input.pad_is_down("LB") or input.pad_is_down("RB")
        or input.pad_is_down("LT") or input.pad_is_down("RT")
        or input.pad_axis("LT") > 0.08 then return false end
    local phone = vise.gameui and vise.gameui.phone
    if phone and phone.is_open and phone.is_open() then return false end
    -- Also check the game's aim action for remapped controls.
    local ok,aim = pcall(call,"PAD::IS_CONTROL_PRESSED","i32,u32->b",0,0xF84FA74F)
    return not (ok and aim)
end

-- Short game-action pulse for standing -> crouch or prone -> crouch.
-- The final mode flag is undocumented. Try false first for a blended change.
local pending, cooldown = nil, 0
local function pulse()
    pcall(call,"PAD::SET_CONTROL_VALUE_NEXT_FRAME","i32,u32,f32->b",0,0xDB096B85,1.0)
end
local function begin(p,m)
    pending={ped=p,from=m,t=0,phase="duck"}
    if m==1 then
        pending.phase="settle"
    else
        pulse()
    end
end
local function advance(dt)
    local a=pending
    local p,m=stance()
    if not p or p~=a.ped or menuGrace>0 or dt>0.5 or (m~=0 and m~=1 and m~=2) then
        pending=nil
        return
    end
    a.t=a.t+dt
    if a.phase=="duck" then
        if m==1 then
            if a.from==2 then
                pending=nil
                owner=nil
                cooldown=0.85
            else
                a.phase="settle"
                a.t=0
            end
        elseif m~=a.from then
            pending=nil
        elseif a.t<0.08 then
            pulse()
        elseif a.t>=1.15 then
            if a.retry then
                vise.log("ProneLab retry crouch with confirmed flag")
                request(p,1,true)
                if a.from==0 then a.phase="settle" a.t=0 else cooldown=1 end
                if a.from==2 then pending=nil end
            else
                vise.log("ProneLab crouch fallback")
                a.retry=true
                a.t=0.1
                request(p,1,false)
            end
        end
    elseif a.phase=="settle" then
        if m~=1 then pending=nil
        elseif a.t>=(a.from==0 and 0.75 or 0.06) then
            request(p,2,false)
            a.phase="check"
            a.t=0
        end
    elseif m==2 then
        owner=p
        pending=nil
        cooldown=0.85
    elseif m~=1 then
        pending=nil
    elseif a.t>=1.25 then
        vise.log("ProneLab mode 2 fallback from crouch")
        if request(p,2,true) then owner=p end
        pending=nil
        cooldown=1
    end
end

-- Only intercept the gameplay duck action. Raw B remains available to VISE.
local DUCK=0xDB096B85
local rest=DUCK
local candidates={}
if vise.joaat then
    for _,name in ipairs({"INPUT_REST","INPUT_PLAYER_REST","INPUT_CONTEXT_REST","INPUT_CROUCH"}) do
        local ok,h=pcall(vise.joaat,name)
        if ok and h~=DUCK then candidates[h]=name end
    end
end
local function probe()
    for h,name in pairs(candidates) do
        local ok,v=pcall(call,"PAD::IS_CONTROL_PRESSED","i32,u32->b",0,h)
        if ok and v then
            if rest~=h then vise.log("ProneLab B detected "..name) end
            rest=h
            return
        end
    end
end
local function block(h)
    pcall(call,"PAD::DISABLE_CONTROL_ACTION","i32,u32,b->",0,h,false)
end
-- Observe only until a hold is established. Never synthesize a tap.
local held
local function controller(dt)
    local i=vise.input
    if not i.pad_is_down("B") then held=nil return end
    local fresh=i.pad_just_pressed("B")
    if not fresh and not held then return end
    if not allowed() or dt>0.5 then held=nil return end
    local p,m=stance()
    if not p or (m~=0 and m~=1 and m~=2) then held=nil return end
    if fresh then
        pending=nil
        rest=DUCK
        held={ped=p,from=m,t=0,settled=0}
        return
    end
    local a=held
    if not a or a.ped~=p then held=nil return end
    a.t=a.t+math.min(dt,0.1)
    if a.t<0.32 then return end
    if not a.started then
        a.started=true
        probe()
    end
    block(DUCK)
    if rest~=DUCK then block(rest) end
    if a.done then return end
    local target=a.from==2 and 0 or 2
    if m==target then
        a.done=true
        if target==2 then owner=p else owner=nil end
        return
    end
    if m~=1 then
        if a.sent or a.seen then a.done=true return end
        if not a.first then
            a.first=a.t
            request(p,1,false)
        elseif not a.retry and a.t-a.first>=0.65 then
            a.retry=true
            request(p,1,true)
        end
        return
    end
    a.seen=true
    a.settled=a.settled+math.min(dt,0.1)
    local delay=(a.from==1 and not a.first) and 0.13 or 0.75
    if a.settled>=delay and a.t>=0.45 then
        if not a.sent then
            a.sent=a.t
            if request(p,target,false) and target==2 then owner=p end
        elseif a.t-a.sent>=1.25 then
            if request(p,target,true) and target==2 then owner=p end
            a.done=true
        end
    end
end
local menu = require("menu_bridge").new()
local page = menu:add_menu("portgb_prone", "Prone", "Posicao do personagem")
local requested, poll_time = false, 0
page:add_action("toggle", "Alternar posicao", "Teclado: " .. settings.key .. ".", function() requested = true end)
menu:sync(true)
vise.on_tick(function(dt)
    poll_time += dt
    if poll_time >= 0.25 then poll_time = 0; menu:poll() end
    if not ready then
        ready=true
        pcall(function() vise.subtitle.show("ProneLab 1.5 ready",2500) end)
    end
    menuGrace=math.max(0,menuGrace-dt)
    cooldown=math.max(0,cooldown-dt)
    if settings.key ~= 0 and vise.input.just_pressed(settings.key) and allowed() then requested=true end
    if pending then advance(dt) return end
    if cooldown>0 or held then return end
    if requested then
        requested=false
        local p,m=stance()
        if m==0 or m==1 or m==2 then begin(p,m) end
    end
end)
vise.on_unload(function(reason)
    if owner and reason~="shutdown" then
        local p,m=stance()
        if p==owner and m==2 then request(p,1,false) end
    end
end)
vise.log("ProneLab | tecla " .. settings.key)
