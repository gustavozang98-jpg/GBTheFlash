"""Operações locais do launcher PortGB. Responde JSON pela saída padrão."""
from pathlib import Path
import base64
import configparser
import json
import os
import re
import runpy
import sys
import tempfile

BIN = Path(__file__).resolve().parent
ROOT = BIN.parent
SETTINGS = ROOT / "data/7952987A/settings.ini"
STARTUP = ROOT / "gbtheflash.ini"
SCHEMA = BIN / "schema-f10.json"
if not SCHEMA.exists():
    SCHEMA = ROOT / "launcher-portgb/schema-f10.json"
GAME = ROOT / "caminho-gta.txt"
replace_file = runpy.run_path(str(BIN / "portgb_arquivos.py"))["replace_file"]


def read_ini(path, section):
    p = configparser.ConfigParser(interpolation=None)
    p.optionxform = str
    if not section:
        if not path.exists():
            return {}
        p.read_string("[flat]\n" + path.read_text(encoding="utf-8-sig"))
        section = "flat"
    else:
        p.read(path, encoding="utf-8-sig")
    return dict(p.items(section)) if p.has_section(section) else {}


def read_picture_settings(path):
    picture = read_ini(path, "picture")
    other = read_ini(path, "untested")
    key = "vehicle_max_texture_quality"
    if key not in picture:
        if key in other:
            picture[key] = other[key]
        elif "vehicle_texture_limit" in picture:
            picture[key] = picture["vehicle_texture_limit"]
        elif "vehicle_texture_limit" in other:
            picture[key] = other["vehicle_texture_limit"]
    return picture


def move_vehicle_texture_to_picture(text):
    # Remove old entries before writing the current choice into [picture].
    # This also handles older profiles that stored the canonical key in [untested].
    return re.sub(r"(?im)^[ \t]*(?:vehicle_texture_limit|vehicle_max_texture_quality)[ \t]*=[^\r\n]*(?:\r?\n|\Z)", "", text)


def write_key(path, section, key, value):
    if not re.fullmatch(r"[A-Za-z0-9_]+", key) or not isinstance(value, str) or any(c in value for c in "\r\n"):
        raise ValueError("Configuração inválida.")
    raw = path.read_bytes()
    text = raw.decode("utf-8-sig")
    if path == SETTINGS and section == "picture" and key == "vehicle_max_texture_quality":
        text = move_vehicle_texture_to_picture(text)
    nl = "\r\n" if "\r\n" in text else "\n"
    if path == ROOT / "bindings.ini" and not section:
        update = runpy.run_path(str(BIN / "controles_launcher.py"))["update_control"]
        result = update(text, key, value, nl)
    else:
        pattern = (r"(?ims)^\[" + re.escape(section) + r"\][^\r\n]*\r?\n(.*?)(?=^\[|\Z)"
                   if section else r"(?ms)\A(.*?)(?=^\[|\Z)")
        match = re.search(pattern, text)
        if not match:
            raise ValueError("Seção ausente: " + section)
        body = match.group(1)
        line = key + " = " + value + nl
        body, count = re.subn(r"(?im)^" + re.escape(key) + r"[ \t]*=[^\r\n]*(?:\r?\n|\Z)", lambda _: line, body)
        if count > 1:
            raise ValueError("Chave duplicada: " + key)
        if not count:
            body += (nl if body and not body.endswith("\n") else "") + line
        result = text[:match.start(1)] + body + text[match.end(1):]
    if result == text:
        return
    fd, tmp = tempfile.mkstemp(prefix=path.name + ".", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(result.encode("utf-8-sig" if raw.startswith(b"\xef\xbb\xbf") else "utf-8"))
        if path.read_bytes() != raw:
            raise ValueError("A configuração mudou durante a gravação.")
        replace_file(tmp, path)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)


def running():
    return runpy.run_path(str(BIN / "iniciar.py"))["runtime_running"]()


def require_closed():
    if running():
        raise ValueError("Feche o jogo antes de alterar os arquivos.")


def api(command, args):
    mods = lambda: runpy.run_path(str(BIN / "gerenciar_mods.py"))
    if command == "status":
        saves = runpy.run_path(str(BIN / "perfis_saves.py"))
        recovered = None
        if not running():
            recovered = saves["recover_missing_selection"]()
        game = GAME.read_text(encoding="utf-8-sig").strip() if GAME.exists() else ""
        # The packaged launcher carries an isolated Python runtime. Older
        # development installs used python-portgb.txt, so keep that as fallback.
        embedded_python = BIN / "python" / "python.exe"
        python_marker = BIN / "python-portgb.txt"
        python = str(embedded_python) if embedded_python.is_file() else ""
        if not python and python_marker.is_file():
            python = python_marker.read_text(encoding="utf-8-sig").strip()
        startup = read_ini(STARTUP, "inicializacao")
        startup.update(read_ini(ROOT / "options.ini", ""))
        manager = mods()
        groups = manager["catalog"]()
        choices = manager["read_choices"](groups)
        preferred = runpy.run_path(str(BIN / "perfil_preferido.py"))
        return {"preferred": preferred["picture"](), "preferredStartup": preferred["startup"](),
                "presence": {"available": "viscord" in groups, "enabled": choices.get("viscord", False)},
                "weather": choices.get("weather", False),
                "root": str(ROOT), "game": game, "gameValid": bool(game and Path(game).is_file()),
                "python": bool(python and Path(python).is_file()), "runtime": (BIN / "gbtheflash-runtime.exe").is_file(),
                "collector": (BIN / 'coletar.py').is_file(),
                "saves": saves["listing"](),
                "controls": runpy.run_path(str(BIN / "controles_launcher.py"))["read"](),
                "running": running(), "message": ("A jogada anterior estava ausente. A original foi selecionada. Seus backups foram preservados." if recovered else ""), "settings": read_picture_settings(SETTINGS) if SETTINGS.exists() else preferred["picture"](),
                "startup": startup}
    if command in ("portgb_saves_select", "portgb_saves_create", "portgb_saves_backup", "portgb_saves_import", "portgb_saves_delete"):
        require_closed()
        saves = runpy.run_path(str(BIN / "perfis_saves.py"))
        if command != "portgb_saves_backup" and not saves["runtime_supported"]():
            raise ValueError("A revisão de suporte às jogadas ainda não está instalada.")
        if command == "portgb_saves_delete":
            saves["delete_profile"](args.get("id"), args.get("confirmation"))
        elif command == "portgb_saves_select":
            saves["select"](args["id"])
        elif command == "portgb_saves_import":
            identifier = saves["import_save"](args["name"], args["folder"])
            saves["select"](identifier)
        elif command == "portgb_saves_create":
            identifier = saves["create"](args["name"], args.get("copyFrom"))
            saves["select"](identifier)
        else:
            saves["backup"](saves["save_root"](saves["selected"]()), "manual")
        return saves["listing"]()
    if command == "portgb_camera_key_save":
        require_closed()
        key = args.get("key")
        if type(key) is not int or not 0 <= key <= 254 or key in (27, 46):
            raise ValueError("Tecla inválida.")
        write_key(SETTINGS, "picture", "portgb_first_person_key", str(key))
        return True
    if command == "portgb_control_save":
        require_closed()
        key, value = args["key"], args["value"]
        write_key(ROOT / "bindings.ini", "", key, value)
        return True
    if command == "portgb_restore_preferred":
        require_closed()
        runpy.run_path(str(BIN / "perfil_preferido.py"))["restore"]()
        return True
    if command in ("portgb_presence_save", "portgb_weather_save"):
        require_closed()
        if type(args.get("enabled")) is not bool:
            raise ValueError("Seleção inválida.")
        manager = mods()
        groups = manager["catalog"]()
        choices = manager["read_choices"](groups)
        key = {"portgb_presence_save": "viscord", "portgb_weather_save": "weather"}[command]
        if key not in groups:
            raise ValueError("Arquivos do recurso ausentes.")
        choices[key] = args["enabled"]
        manager["save"](choices)
        return True
    if command == "portgb_mods_list":
        return mods()["listing"]()
    if command == "portgb_mods_save":
        require_closed()
        mods()["save"](args["choices"])
        return True
    if command in ("portgb_mod_config_get", "portgb_mod_config_save"):
        settings = runpy.run_path(str(BIN / "mod_configuracoes.py"))
        mod = args["id"]
        if mod not in mods()["catalog"]():
            raise ValueError("Mod não encontrado.")
        if command == "portgb_mod_config_get":
            return settings["describe"](mod)
        require_closed()
        return settings["save"](mod, args["values"])
    if command == "save_settings":
        require_closed()
        allowed = {o["key"]: o["choices"] for o in json.loads(SCHEMA.read_text(encoding="utf-8"))}
        for key, value in args["changes"].items():
            if key.startswith("neural_") and (key not in allowed or value not in allowed[key]):
                raise ValueError("Valor neural fora do limite: " + key)
            if key == "vehicle_max_texture_quality" and value not in allowed[key]:
                raise ValueError("Valor de textura de veículos inválido.")
        for key, value in args["changes"].items():
            if key not in allowed:
                raise ValueError("Opção desconhecida: " + key)
            # Mantém compatibilidade com runtimes anteriores ao modo Nativo.
            if key == 'neural_rendering_scale' and value == 'native':
                value = '100%'
            write_key(SETTINGS, "picture", key, value)
        return read_picture_settings(SETTINGS)
    if command == "save_startup":
        require_closed()
        key, value = args["key"], args["value"]
        if key == 'coleta_automatica':
            if value not in ('true', 'false'):
                raise ValueError('Escolha ligado ou desligado para a coleta.')
            if value == 'true' and not (BIN / 'coletar.py').is_file():
                raise ValueError('Coletor local ausente. Reinstale o launcher para ativar a coleta.')
        allowed = set(read_ini(STARTUP, "inicializacao"))
        if key == "stream_budget":
            write_key(ROOT / "options.ini", "", key, value)
        elif key in allowed:
            write_key(STARTUP, "inicializacao", key, value)
        else:
            raise ValueError("Opção de inicialização desconhecida.")
        result = read_ini(STARTUP, "inicializacao")
        result.update(read_ini(ROOT / "options.ini", ""))
        return result
    if command == "select_game":
        require_closed()
        game = Path(args["path"]).resolve()
        if game.name.lower() != "game_scarlett_master.exe" or not game.is_file():
            raise ValueError("Selecione game_scarlett_master.exe.")
        GAME.write_text(str(game) + "\n", encoding="utf-8")
        return True
    if command == "read_log":
        result = []
        for name in ("play.log", "play.log.err"):
            p = ROOT / "logs" / name
            if p.is_file():
                with p.open("rb") as f:
                    f.seek(max(0, p.stat().st_size - 65536))
                    result.append(name + "\n" + f.read().decode("utf-8", "replace"))
        return "\n\n".join(result)
    if command in ("residual_sessions", "close_residual_session"):
        proc = runpy.run_path(str(BIN / "sessao_processos.py"))
        game = GAME.read_text(encoding="utf-8-sig").strip() if GAME.exists() else ""
        if command == "residual_sessions":
            return proc["sessions"](ROOT, game)
        proc["close_residual"](int(args["pid"]), ROOT, game)
        return True
    raise ValueError("Comando desconhecido.")


if __name__ == "__main__":
    try:
        command = sys.argv[1]
        args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
        print(json.dumps(api(command, args), ensure_ascii=True))
    except (OSError, ValueError, KeyError, TypeError, configparser.Error) as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
