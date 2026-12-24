"""Perfil de preferências PortGB. Preserva escolhas pessoais entre inicializações."""
from pathlib import Path
import configparser
import json
import os
import runpy
import tempfile
import re
from datetime import datetime

BIN = Path(__file__).resolve().parent
ROOT = BIN.parent
PROFILE = BIN / "perfil-preferido.json"
F10_PROFILE = BIN / "perfil-preferido-f10.ini"
BINDINGS_PROFILE = BIN / "perfil-preferido-bindings.ini"
PICTURE = ROOT / "data/7952987A/settings.ini"
FILES = {
    "picture": PICTURE,
    "startup": ROOT / "gbtheflash.ini",
    "options": ROOT / "options.ini",
    "bindings": ROOT / "bindings.ini",
    "controls": ROOT / "controls.ini",
    "mod_settings": BIN / "mod-configuracoes.json",
    "menu_settings": BIN / "plugins/vise-menu-settings.json",
}
replace_file = runpy.run_path(str(BIN / "portgb_arquivos.py"))["replace_file"]

def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temp = tempfile.mkstemp(dir=path.parent, prefix=path.name + ".", suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
        replace_file(temp, path)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)

def remove_presentation(text):
    """Descarta a antiga resolução de apresentação da seção de imagem."""
    section = re.search(r"(?ms)^\[picture\][^\r\n]*\r?\n(.*?)(?=^\[|\Z)", text)
    if not section:
        return text
    body = re.sub(r"(?im)^[ \t]*presentation_resolution[ \t]*=[^\r\n]*(?:\r?\n|\Z)", "", section[1])
    return text[:section.start(1)] + body + text[section.end(1):]

def retire_presentation(include_live=False):
    """Migra preferências antigas com backup. A sessão ativa fica intacta."""
    paths = [F10_PROFILE] + ([PICTURE] if include_live else [])
    changes = []
    for path in paths:
        if not path.is_file():
            continue
        raw = path.read_bytes()
        text = raw.decode("utf-8-sig")
        cleaned = remove_presentation(text)
        if cleaned != text:
            changes.append((path, raw, cleaned.encode("utf-8-sig" if raw.startswith(b"\xef\xbb\xbf") else "utf-8")))
    if PROFILE.is_file():
        raw = PROFILE.read_bytes()
        data = json.loads(raw.decode("utf-8-sig"))
        picture_text = data.get("files", {}).get("picture")
        if isinstance(picture_text, str) and (cleaned := remove_presentation(picture_text)) != picture_text:
            data["files"]["picture"] = cleaned
            changes.append((PROFILE, raw, (json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode("utf-8")))
    if not changes:
        return []
    backup = ROOT / "lixo/arquivos" / ("apresentacao-" + datetime.now().strftime("%Y%m%d-%H%M%S-%f"))
    backup.mkdir(parents=True)
    for path, raw, _ in changes:
        if path.read_bytes() != raw:
            raise RuntimeError("Configuração alterada durante a migração.")
        (backup / path.name).write_bytes(raw)
    written = []
    try:
        for path, raw, cleaned in changes:
            if path.read_bytes() != raw:
                raise RuntimeError("Configuração alterada durante a migração.")
            write(path, cleaned)
            written.append((path, raw))
    except (OSError, RuntimeError):
        for path, raw in reversed(written):
            write(path, raw)
        raise
    return [str(path) for path, _, _ in changes]

def capture(config_only=False, exact=False):
    """Captura preferências. A captura exata apenas lê os arquivos ativos."""
    if not exact:
        runpy.run_path(str(BIN / "iniciar.py"))["require_idle"]()
    manager = runpy.run_path(str(BIN / "gerenciar_mods.py"))
    sources = set(FILES.values()) | {manager["CONFIG"], manager["PENDING"]}
    before = {p: p.read_bytes() if p.is_file() else None for p in sources}
    schema_path = BIN / 'schema-f10.json'
    if not schema_path.is_file():
        schema_path = ROOT / 'launcher-portgb/schema-f10.json'
    schema = json.loads(schema_path.read_text(encoding="utf-8"))
    choices = manager["read_choices"](manager["catalog"]())
    text = remove_presentation(PICTURE.read_text(encoding="utf-8-sig"))
    previous_files = profile() if config_only else {}
    previous_picture = picture() if config_only else {}
    import re
    edit_picture = runpy.run_path(str(BIN / "perfil_f10.py"))["_edit"]
    section = re.search(r"(?ms)^\[picture\][^\r\n]*\r?\n(.*?)(?=^\[|\Z)", text)
    if not section:
        raise ValueError("Seção picture ausente para o perfil F10.")
    current = configparser.ConfigParser(interpolation=None, strict=False)
    current.read_string(text)
    resolved = {}
    # Uma escolha explícita permanece intacta. Para valores herdados,
    # conserve a preferência efetiva anterior quando ela for selecionável.
    for item in (() if exact else schema):
        key = item["key"]
        value = current.get("picture", key, fallback="default")
        if value != "default":
            continue
        for candidate in (previous_picture.get(key), item.get("defaultValue")):
            if candidate and candidate != "default" and candidate in item["choices"]:
                resolved[key] = candidate
                break
    if not exact:
        text = edit_picture(text, section, resolved)
    weather = "on" if choices.get("weather", False) else "off"
    if not exact and re.search(r"(?im)^random_weather\s*=", text):
        text = re.sub(r"(?im)^(random_weather\s*=\s*)[^\r\n]*", lambda m: m.group(1) + weather, text)
    elif not exact:
        text = text.replace("[picture]", "[picture]\nrandom_weather = " + weather, 1)
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    parser.read_string(text)
    files = {key: path.read_text(encoding="utf-8-sig") for key, path in FILES.items() if path.is_file()}
    effective_mods = runpy.run_path(str(BIN / 'mod_configuracoes.py'))['values']()
    if 'mod_settings' in files:
        saved_mods = json.loads(files['mod_settings'])
        saved_mods.update(effective_mods)
        files['mod_settings'] = json.dumps(saved_mods, ensure_ascii=False, indent=2) + '\n'
    if "menu_settings" in files:
        menu = json.loads(files["menu_settings"])
        menu.setdefault("ui", {}).setdefault("language", "pt-BR")
        if 'menu' in effective_mods:
            current = effective_mods['menu']
            menu['ui'].update(toggle_vk=current['toggle'], gamepad_enabled=current['gamepad'],
                              sound_haptics=current['haptics'])
        files["menu_settings"] = json.dumps(menu, ensure_ascii=False, indent=2) + "\n"
    files["picture"] = text
    files["mods"] = json.dumps(choices, ensure_ascii=False, indent=2) + "\n"
    if config_only:
        # Atualizar os padrões das configurações preserva a seleção de mods.
        for key in ("mods", "mod_settings", "menu_settings"):
            if key in previous_files:
                files[key] = previous_files[key]
    profile_data = (json.dumps({"version": 1, "files": files}, ensure_ascii=False, indent=2) + "\n").encode()
    if any((p.read_bytes() if p.is_file() else None) != data for p, data in before.items()):
        raise RuntimeError("As preferências mudaram durante a captura. Tente novamente.")
    outputs = [(PROFILE, profile_data), (F10_PROFILE, text.encode("utf-8"))]
    if "bindings" in files:
        outputs.append((BINDINGS_PROFILE, files["bindings"].encode("utf-8")))
    previous = [(path, path.read_bytes() if path.exists() else None) for path, _ in outputs]
    written = []
    try:
        for path, data in outputs:
            write(path, data)
            written.append(path)
    except OSError:
        for path, old in reversed(previous):
            if path in written:
                if old is None:
                    path.unlink(missing_ok=True)
                else:
                    write(path, old)
        raise
    return len(parser["picture"])

def profile():
    if not PROFILE.exists():
        return {}
    data = json.loads(PROFILE.read_text(encoding="utf-8"))
    if data.get("version") != 1 or not isinstance(data.get("files"), dict):
        raise ValueError("Perfil PortGB inválido.")
    files = data["files"]
    if isinstance(files.get("picture"), str):
        files["picture"] = remove_presentation(files["picture"])
    return files

def picture():
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    text = profile().get("picture", "")
    if text:
        parser.read_string(text)
    return dict(parser.items("picture")) if parser.has_section("picture") else {}

def startup():
    files = profile()
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    if files.get("startup"):
        parser.read_string(files["startup"])
    result = dict(parser.items("inicializacao")) if parser.has_section("inicializacao") else {}
    if files.get("options"):
        flat = configparser.ConfigParser(interpolation=None, strict=False)
        flat.read_string("[flat]\n" + files["options"])
        result.update(flat["flat"])
    return result

def ensure():
    """Inicializa uma instalação sem escolhas locais."""
    files = profile()
    if files and not PICTURE.exists():
        write(PICTURE, files["picture"].encode())

def preserve_mod_options(preferred_text, current_text):
    """Mantém a seleção atual dos mods ao restaurar as configurações."""
    import re
    edit = runpy.run_path(str(BIN / "perfil_f10.py"))["_edit"]
    section = re.search(r"(?ms)^\[picture\][^\r\n]*\r?\n(.*?)(?=^\[|\Z)", preferred_text)
    if not section:
        raise ValueError("Seção picture ausente no perfil.")
    def mod_key(key):
        return key == "random_weather" or key.startswith("portgb_mod_")
    def picture(text):
        parser = configparser.ConfigParser(interpolation=None, strict=False)
        parser.read_string(text)
        return parser["picture"]
    preferred, current = picture(preferred_text), picture(current_text)
    keys = {key for key in preferred if mod_key(key)} | {key for key in current if mod_key(key)}
    return edit(preferred_text, section, {key: current.get(key) for key in keys})

def restore():
    runpy.run_path(str(BIN / "iniciar.py"))["require_idle"]()
    files = profile()
    if not files or "picture" not in files:
        raise ValueError("Perfil preferido indisponível.")
    # Restaurar os padrões gráficos não altera os mods nem suas configurações.
    current_picture = PICTURE.read_text(encoding="utf-8-sig") if PICTURE.is_file() else "[picture]\n"
    picture = preserve_mod_options(files["picture"], current_picture)
    paths = {k: p for k, p in FILES.items() if k not in ("mod_settings", "menu_settings")}
    changes = [(paths[k], (picture if k == "picture" else value).encode("utf-8"))
               for k, value in files.items() if k in paths]
    previous = [(p, p.read_bytes() if p.exists() else None) for p, _ in changes]
    done = []
    try:
        for path, data in changes:
            write(path, data)
            done.append(path)
    except OSError:
        for path, old in reversed(previous):
            if path not in done:
                continue
            if old is None:
                path.unlink(missing_ok=True)
            else:
                write(path, old)
        raise

if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["capturar"]:
        print("Perfil capturado. Opções de imagem:", capture())
    elif sys.argv[1:] == ["capturar-configuracoes"]:
        print("Configurações capturadas. Opções de imagem:", capture(config_only=True))
    elif sys.argv[1:] == ["capturar-atual"]:
        print("Preferências atuais capturadas. Opções de imagem:", capture(exact=True))
    elif sys.argv[1:] == ["restaurar"]:
        restore()
    else:
        raise SystemExit("Use capturar, capturar-configuracoes ou restaurar.")
