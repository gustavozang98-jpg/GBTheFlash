"""Opções expostas pelos mods PortGB. Valida valores antes de gravar arquivos."""
from pathlib import Path
import json
import os
import tempfile
import re
import runpy

ROOT = Path(__file__).resolve().parent
F10 = runpy.run_path(str(ROOT / "mod_f10.py"))
replace_file = runpy.run_path(str(ROOT / "portgb_arquivos.py"))["replace_file"]
CONFIG = ROOT / "mod-configuracoes.json"
LUA = ROOT / "scripts/lib/portgb_mod_settings.luau"
MENU = ROOT / "plugins/vise-menu-settings.json"
SCHEMA = {
    "prone": [
        ("key", "Tecla para alternar posição", "key", 97, None)],
    "cidade-viva": [
        ("interval", "Intervalo de observação (segundos)", "select", 2, [2, 4, 8]),
        ("drivers", "Ajustar motoristas ambientes", "bool", True, None),
        ("looks", "Olhares ocasionais dos pedestres", "bool", True, None)],
    "menu": [
        ("toggle", "Tecla do VISE Menu", "key", 115, None),
        ("gamepad", "Navegação do menu pelo controle", "bool", False, None),
        ("haptics", "Sensação sonora do menu", "bool", False, None)],
    "living-traffic": [
        ("enabled", "Densidade dinâmica", "bool", True, None),
        ("master", "Densidade geral", "number", 0.85, [0.4, 1.5, 0.05]),
        ("cap", "Limite de pico", "number", 1.35, [1.1, 1.8, 0.05]),
        ("hud", "Mostrar informações na tela", "bool", False, None),
        ("audio", "Áudio ambiente de multidão", "bool", True, None)],
}
DEFAULT = {mod: {key: default for key, _, _, default, _ in fields}
           for mod, fields in SCHEMA.items()}

def read_json(path, default):
    return json.loads(path.read_text(encoding="utf-8-sig")) if path.is_file() else default

def key_value(value):
    if type(value) is int and 0 <= value <= 254 and value not in (27, 46):
        return value
    if value == "Nenhuma":
        return 0
    if isinstance(value, str):
        m = re.fullmatch(r"NUMPAD([0-9])", value)
        if m:
            return 96 + int(m.group(1))
        m = re.fullmatch(r"F([1-9]|1[0-9]|2[0-4])", value)
        if m:
            return 111 + int(m.group(1))
    return None

def valid_value(kind, value, options):
    if kind == "bool":
        return type(value) is bool
    if kind == "key":
        return type(value) is int and key_value(value) is not None
    if kind == "number":
        return type(value) in (int, float) and options[0] <= value <= options[1]
    return kind == "select" and value in options

def values():
    result = {mod: dict(v) for mod, v in DEFAULT.items()}
    saved = read_json(CONFIG, {})
    for mod, fields in SCHEMA.items():
        for key, _, kind, default, options in fields:
            value = saved.get(mod, {}).get(key, default)
            if kind == "key":
                value = key_value(value)
            if valid_value(kind, value, options):
                result[mod][key] = value
    menu = read_json(MENU, {})
    ui = menu.get("ui", {})
    native_key = key_value(ui.get("toggle_vk"))
    if native_key is not None:
        result["menu"]["toggle"] = native_key
    for field, native in (("gamepad", "gamepad_enabled"), ("haptics", "sound_haptics")):
        if type(ui.get(native)) is bool:
            result["menu"][field] = ui[native]
    f10 = F10
    ini = f10["read"]()
    for mod, fields in SCHEMA.items():
        for name, _, kind, _, options in fields:
            value = f10["decode"](ini.get(f10["key"](mod, name)), kind)
            if value is not None and valid_value(kind, value, options):
                result[mod][name] = value
    return result

def describe(mod):
    if mod not in SCHEMA:
        return {"fields": [], "values": {}, "defaults": {}}
    defaults = dict(DEFAULT[mod])
    profile = read_json(ROOT / "perfil-preferido.json", {}).get("files", {})
    try:
        preferred = json.loads(profile.get("mod_settings", "{}")).get(mod, {})
        for key, _, kind, _, options in SCHEMA[mod]:
            value = preferred.get(key, defaults[key])
            if kind == "key":
                value = key_value(value)
            if valid_value(kind, value, options):
                defaults[key] = value
    except (ValueError, TypeError, KeyError):
        pass
    return {"fields": [{"key": k, "label": label, "type": kind, "options": opts}
                       for k, label, kind, _, opts in SCHEMA[mod]],
            "values": values()[mod], "defaults": defaults}

def lua_value(value):
    if type(value) is bool:
        return "true" if value else "false"
    if type(value) in (int, float):
        return str(value)
    if type(value) is str:
        return json.dumps(value, ensure_ascii=True)
    if type(value) is dict:
        return "{" + ",".join("[" + lua_value(k) + "]=" + lua_value(v) for k, v in value.items()) + "}"
    raise ValueError("Valor Luau inválido.")

def lua_module(current):
    f10 = F10
    links = {f10["key"](mod, field): [mod, field]
             for mod, fields in SCHEMA.items() for field, _, _, _, _ in fields}
    link_text = "{" + ",".join("[" + lua_value(k) + "]={" + lua_value(v[0]) + "," + lua_value(v[1]) + "}"
                               for k, v in links.items()) + "}"
    return ("-- Gerado pelo launcher PortGB.\nlocal config = " + lua_value(current) +
        "\nconfig.population = {crowd = 1, traffic = 1, parked = -1, interior = 1}\nconfig.revision = 0\nlocal links = " + link_text + "\n" +
        """if vise.events and vise.events.on then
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
""")

def sync_lua():
    menu = read_json(MENU, {})
    ui = menu.setdefault("ui", {})
    current = values()
    changed = False
    if not ui.get("language"):
        ui["language"] = "pt-BR"
        changed = True
    for key, value in (("toggle_vk", current["menu"]["toggle"]),
                       ("gamepad_enabled", current["menu"]["gamepad"]),
                       ("sound_haptics", current["menu"]["haptics"])):
        if ui.get(key) != value:
            ui[key] = value
            changed = True
    if changed:
        atomic_write(MENU, json.dumps(menu, ensure_ascii=False, indent=2) + "\n")
    data = lua_module(current)
    if not LUA.exists() or LUA.read_text(encoding="utf-8") != data:
        atomic_write(LUA, data)

def atomic_write(path, data):
    fd, name = tempfile.mkstemp(dir=path.parent, prefix=path.name + ".", suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(data)
        replace_file(name, path)
    finally:
        if os.path.exists(name):
            os.unlink(name)

def save(mod, changes):
    if mod not in SCHEMA or not isinstance(changes, dict):
        raise ValueError("Mod sem opções configuráveis.")
    fields = {k: (kind, opts) for k, _, kind, _, opts in SCHEMA[mod]}
    if set(changes) != set(fields):
        raise ValueError("Opções incompletas ou desconhecidas.")
    for key, value in changes.items():
        kind, options = fields[key]
        if not valid_value(kind, value, options):
            raise ValueError("Valor inválido para " + key)
    current = values()
    current[mod] = changes
    used = [current["prone"]["key"]] if current["prone"]["key"] != 0 else []
    if len(used) != len(set(used)) or (current["menu"]["toggle"] and current["menu"]["toggle"] in used):
        raise ValueError("Escolha teclas diferentes para os atalhos dos mods.")
    native = read_json(MENU, {})
    native.setdefault("ui", {}).update({
        "toggle_vk": current["menu"]["toggle"],
        "gamepad_enabled": current["menu"]["gamepad"], "sound_haptics": current["menu"]["haptics"]})
    # Restaura os arquivos anteriores se uma gravação falhar.
    files = [(CONFIG, json.dumps(current, ensure_ascii=False, indent=2) + "\n"),
             (LUA, lua_module(current)),
             (MENU, json.dumps(native, ensure_ascii=False, indent=2) + "\n")]
    previous = [(p, p.read_text(encoding="utf-8-sig") if p.exists() else None) for p, _ in files]
    written = []
    try:
        for path, data in files:
            atomic_write(path, data)
            written.append(path)
    except OSError:
        for path, data in reversed(previous):
            if path in written:
                if data is None:
                    path.unlink(missing_ok=True)
                else:
                    atomic_write(path, data)
        raise
    F10["update_fields"](mod, changes)
    sync_lua()
    return describe(mod)
