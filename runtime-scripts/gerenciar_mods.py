"""Gerencia entradas de mods do VISE antes de iniciar o jogo."""
from pathlib import Path
import argparse
import base64
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
import runpy

files = runpy.run_path(str(Path(__file__).resolve().parent / "portgb_arquivos.py"))
replace_file, move_file = files["replace_file"], files["move_file"]

ROOT = Path(__file__).resolve().parent
F10 = runpy.run_path(str(ROOT / "mod_f10.py"))
CONFIG = ROOT / "mods-portgb.json"
PENDING = ROOT / "mods-novos.pending.json"
JOURNAL = ROOT / "mods-operacao.json"

# Somente pontos de entrada são movidos. Bibliotecas e dados permanecem no lugar.
GROUPS = {
    "viscord": ("Viscord", "Presença do jogo no Discord local.",
                ["plugins/Viscord.asi", "plugins/Viscord.ini"]),
    "weather": ("Random Weather", "Variação automática do clima.", []),
    "dismemberment": ("Dismemberment", "Efeitos visuais de dano.",
                      ["plugins/Dismemberment.asi"]),
    "menu": ("VISE Menu", "Menu de mods do jogo, com tecla configurável.",
             ["plugins/vise-menu.asi"]),
}
SUPPORT = ["plugins/vise-luau.asi", "plugins/vise-textures.asi",
           "plugins/vise-vfs.asi", "plugins/portgb-vise-keys.asi", "scripts/portgb_random_weather.luau",
           "scripts/portgb_population.luau"]
REMOVED_MODS = (
    "scripts/ProneLab.luau",
    "scripts/ProneToggle.luau",
    "scripts/ProneToggle.lua",
    "scripts/CidadeViva.luau",
    "scripts/cidade_viva.luau",
    "scripts/LivingLeonida.luau",
    "scripts/living_leonida.luau",
    "scripts/living_leoneda.luau",
    "plugins/Spotify.asi",
    "mods/Spotify.asi",
    "mods/Spotify.dll",
    "plugins/ProneToggle.asi",
    "mods/ProneToggle.asi",
    "mods/ProneToggle.dll",
    "scripts/portgb_cidade_viva.luau",
    "scripts/portgb_living_traffic.luau",
    "scripts/spotify_phone.luau",
    "plugins/spotify_phone.asi",
    "plugins/vi_radio.asi",
    "plugins/vi_radio.toml",
    "mods/BriansMarina.dll",
    "scripts/TheBigW.luau",
    "scripts/the_big_w.luau",
    "scripts/the-big-w.luau",
    "plugins/TheBigW.asi",
    "plugins/the_big_w.asi",
    "plugins/the-big-w.asi",
    "mods/TheBigW.asi",
    "mods/the_big_w.asi",
    "mods/the-big-w.asi",
    "mods/TheBigW.dll",
    "mods/the_big_w.dll",
    "mods/the-big-w.dll",
)
REMOVED_NAME_TOKENS = ("pronelab", "pronetoggle", "portgbcidadeviva", "cidadeviva",
                      "portgblivingtraffic", "livingleonida", "livingleoneda", "livingleonda",
                      "spotify", "briansmarina", "viradio", "thebigw")


def is_removed_name(name):
    normalized = re.sub(r"[^a-z0-9]", "", Path(name).stem.lower())
    return any(token in normalized for token in REMOVED_NAME_TOKENS)


def purge_retired():
    for rel in REMOVED_MODS:
        for path in pair(rel):
            if path.is_file() and not path.is_symlink():
                path.unlink()
    for parent in (ROOT / "plugins", ROOT / "plugins" / ".disabled",
                   ROOT / "scripts", ROOT / "scripts" / ".disabled",
                   ROOT / "mods", ROOT / "mods" / ".disabled"):
        if not parent.is_dir() or parent.is_symlink() or not parent.resolve().is_relative_to(ROOT):
            continue
        for path in parent.iterdir():
            if not is_removed_name(path.name) or path.is_symlink():
                continue
            if path.is_dir():
                shutil.rmtree(path)
            elif path.is_file():
                path.unlink()


def safe(rel):
    p = Path(rel)
    if p.is_absolute() or ".." in p.parts or len(p.parts) != 2 or p.parts[0] not in ("plugins", "scripts", "mods"):
        raise ValueError("Caminho de mod inválido.")
    target = ROOT / p
    if not target.resolve().is_relative_to(ROOT) or target.is_symlink():
        raise ValueError("Destino fora do port.")
    return target


def pair(rel):
    p = safe(rel)
    disabled = p.parent / ".disabled" / p.name
    if not disabled.resolve().is_relative_to(ROOT) or disabled.is_symlink():
        raise ValueError("Destino desativado inválido.")
    return p, disabled


def write_json(path, value):
    fd, tmp = tempfile.mkstemp(prefix=path.name + ".", suffix=".tmp", dir=ROOT)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as out:
            json.dump(value, out, ensure_ascii=False, indent=2)
            out.write("\n")
        replace_file(tmp, path)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)


def catalog():
    groups = {k: (name, desc, list(paths)) for k, (name, desc, paths) in GROUPS.items()}
    known = set(SUPPORT)
    known.update(REMOVED_MODS)
    for _, _, paths in groups.values():
        known.update(paths)
    # A instalação antiga é migrada com o jogo fechado em apply().
    known.add("mods/Viscord.asi")
    known.add("plugins/vise-menu.asi")
    known.add("scripts/portgb_mod_menu.luau")
    known.update(("plugins/portgb-social-voz.asi", "scripts/portgb_social.luau", "mods/TAMED.asi"))
    for folder, extensions in (("plugins", (".asi",)), ("scripts", (".luau", ".lua")), ("mods", (".asi", ".dll"))):
        for directory in (ROOT / folder, ROOT / folder / ".disabled"):
            if not directory.is_dir():
                continue
            for p in sorted(directory.iterdir()):
                if not p.is_file() or p.suffix.lower() not in extensions:
                    continue
                if directory.name == ".disabled" and folder == "scripts" and p.name in ("starter_demo.luau", "starter_demo_2.luau"):
                    continue
                rel = folder + "/" + p.name
                if rel in known or is_removed_name(p.name):
                    continue
                # O identificador deriva do caminho para manter a seleção estável.
                key = "extra-" + base64.urlsafe_b64encode(rel.encode()).decode().rstrip("=")
                groups[key] = (p.stem, "Mod adicional encontrado na pasta do port.", [rel])
                known.add(rel)
    return {k: v for k, v in groups.items()
            if any(any(p.is_file() for p in pair(rel)) for rel in v[2])
            or (k == "weather" and any(p.is_file() for p in pair("scripts/portgb_random_weather.luau")))
            or (k == "viscord" and any(p.is_file() for p in pair("mods/Viscord.asi")))}


def migrate_viscord():
    """Move o plugin e seu INI juntos para o host VISE, preservando a seleção."""
    moves = []
    for name in ("Viscord.asi", "Viscord.ini"):
        for old, new in zip(pair("mods/" + name), pair("plugins/" + name)):
            if old.exists():
                if new.exists():
                    raise ValueError("Conflito ao migrar Viscord: " + name)
                moves.append((old, new))
    done = []
    try:
        for old, new in moves:
            new.parent.mkdir(parents=True, exist_ok=True)
            move_file(old, new)
            done.append((old, new))
    except (OSError, ValueError):
        for old, new in reversed(done):
            move_file(new, old)
        raise


def write_localized(target, original_hash, transform):
    old = target.read_bytes()
    if hashlib.sha256(old).hexdigest() != original_hash:
        return
    new = transform(old)
    if new == old:
        return
    backup = ROOT.parent / "lixo/arquivos" / (target.name + "-" + original_hash[:12] + ".bak")
    backup.parent.mkdir(parents=True, exist_ok=True)
    if not backup.exists():
        with backup.open("xb") as out:
            out.write(old)
    if hashlib.sha256(backup.read_bytes()).hexdigest() != original_hash:
        raise ValueError("Backup de tradução divergente.")
    fd, temp = tempfile.mkstemp(dir=target.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as out:
            out.write(new)
        replace_file(temp, target)
    finally:
        if os.path.exists(temp):
            os.unlink(temp)


def localize_viscord():
    """Atualiza somente o INI original conhecido, preservando configurações pessoais."""
    template = ROOT / "viscord-pt-br.ini"
    if not template.is_file():
        return
    original_hash = "edd6245fce4d02a1c10be7fa504e6448504f4ebeb40fe42267e615bd91c3d081"
    for target in pair("plugins/Viscord.ini"):
        if target.is_file():
            write_localized(target, original_hash, lambda _: template.read_bytes())


def read_choices(groups):
    stored = json.loads(CONFIG.read_text(encoding="utf-8")) if CONFIG.exists() else {}
    if not isinstance(stored, dict):
        raise ValueError("Configuração de mods inválida.")
    pending = {}
    if PENDING.exists():
        pending = json.loads(PENDING.read_text(encoding="utf-8"))
        if not isinstance(pending, dict) or any(type(v) is not bool for v in pending.values()):
            raise ValueError("Seleção pendente inválida.")
        stored.update(pending)
    result = {k: bool(stored.get(k, k == "weather" or any(pair(rel)[0].is_file() for rel in paths)))
              for k, (_, _, paths) in groups.items()}
    result = F10["active"](result)
    if "weather" in result:
        weather = F10["decode"](F10["read"]().get("random_weather"), "bool")
        if weather is not None:
            result["weather"] = weather
    # Uma seleção pendente é mais recente que o estado salvo pelo F10.
    result.update({k: v for k, v in pending.items() if k in result})
    return result


def listing():
    groups = catalog()
    choices = read_choices(groups)
    log = ROOT / "vise.log"
    errors = {}
    if log.is_file():
        with log.open("rb") as f:
            f.seek(max(0, log.stat().st_size - 524288))
            lines = f.read().decode("utf-8", "replace").splitlines()
        for line in lines:
            match = re.search(r"plugin '([^']+)' initialization failed \(([^)]+)\)", line)
            if match:
                errors[match.group(1).lower()] = match.group(2)
    def last_error(paths):
        return next((errors[Path(rel).name.lower()] for rel in paths
                     if Path(rel).name.lower() in errors), "")

    return [{"id": k, "nome": name,
             "descricao": desc + (" · Falha no último log: " + last_error(paths) if last_error(paths) else ""),
             "enabled": choices[k],
             "completo": all(any(p.is_file() for p in pair(rel)) for rel in paths),
             "ultimo_erro": last_error(paths)}
            for k, (name, desc, paths) in groups.items() if k != "weather"]


def save(choices):
    groups = catalog()
    visible = set(groups) - {"weather"}
    if (not isinstance(choices, dict) or set(choices) not in (visible, set(groups))
            or any(type(v) is not bool for v in choices.values())):
        raise ValueError("A lista de mods mudou. Reabra a aba Mods.")
    # O clima é controlado pelo F10 e permanece no catálogo interno.
    choices = dict(choices)
    if "weather" in groups and "weather" not in choices:
        choices["weather"] = read_choices(groups)["weather"]
    paths = (CONFIG, F10["INI"], PENDING)
    previous = {p: p.read_bytes() if p.is_file() else None for p in paths}
    try:
        write_json(CONFIG, choices)
        F10["update_choices"](choices)
        PENDING.unlink(missing_ok=True)
    except (OSError, ValueError, RuntimeError):
        for path, data in previous.items():
            if data is None:
                path.unlink(missing_ok=True)
            elif not path.is_file() or path.read_bytes() != data:
                fd, temp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
                try:
                    with os.fdopen(fd, "wb") as out:
                        out.write(data)
                    replace_file(temp, path)
                finally:
                    if os.path.exists(temp):
                        os.unlink(temp)
        raise


def recover():
    if not JOURNAL.exists():
        return
    moves = json.loads(JOURNAL.read_text(encoding="utf-8"))
    for rel, enabled in reversed(moves):
        active, disabled = pair(rel)
        src, dst = (disabled, active) if enabled else (active, disabled)
        if src.exists() and dst.exists():
            raise ValueError("Conflito ao recuperar mod: " + rel)
        if dst.exists():
            src.parent.mkdir(parents=True, exist_ok=True)
            move_file(dst, src)
    JOURNAL.unlink()


def apply(no_mods=False, recovery=False):
    # O chamador confirma que o runtime está fechado.
    recover()
    # Purge these retired entries from both active and disabled slots. They
    # must not reappear as "extra" mods after upgrading an existing install.
    purge_retired()
    migrate_viscord()
    localize_viscord()
    groups = catalog()
    choices = read_choices(groups)
    saved_config = json.loads(CONFIG.read_text(encoding="utf-8")) if CONFIG.exists() else {}
    stale = isinstance(saved_config, dict) and any(key not in groups for key in saved_config)
    if (PENDING.exists() or not CONFIG.exists() or stale
            or ("weather" in groups and "weather" not in saved_config)):
        save(choices)
    plan = {}
    for key, (_, _, paths) in groups.items():
        configured = key in F10["MODS"]
        enabled = not recovery and not no_mods and choices[key]
        for rel in paths:
            plan[rel] = enabled
    # Support files only run when an enabled optional mod needs the VISE host.
    # With mods disabled, no third-party plugin or helper script is forced on.
    enabled_mods = not recovery and not no_mods and any(choices.values())
    for rel in SUPPORT:
        if rel == "scripts/portgb_random_weather.luau":
            plan[rel] = not recovery and choices.get("weather", False) and not no_mods
        elif rel == "scripts/portgb_population.luau":
            plan[rel] = enabled_mods
        else:
            plan[rel] = enabled_mods
    moves = []
    for rel, enabled in plan.items():
        active, disabled = pair(rel)
        if active.exists() and disabled.exists():
            raise ValueError("Há duas cópias do mod: " + rel)
        if not active.exists() and not disabled.exists():
            if enabled and rel not in SUPPORT:
                raise ValueError("Arquivo do mod ausente: " + rel)
            continue
        if (enabled and disabled.exists()) or (not enabled and active.exists()):
            moves.append([rel, enabled])
    if not moves:
        return
    # Um save pode depender do conteúdo de um mod. Preserve a jogada antes
    # de mudar os arquivos carregados na próxima sessão.
    saves = runpy.run_path(str(ROOT / "perfis_saves.py"))
    for backup in saves["backup_all"]("antes-mods"):
        print("Cópia dos saves antes de alterar mods: " + str(backup), flush=True)
    write_json(JOURNAL, moves)
    try:
        for rel, enabled in moves:
            active, disabled = pair(rel)
            src, dst = (disabled, active) if enabled else (active, disabled)
            dst.parent.mkdir(parents=True, exist_ok=True)
            if dst.exists():
                raise ValueError("Destino já existe: " + rel)
            move_file(src, dst)
    except (OSError, ValueError):
        recover()
        raise
    JOURNAL.unlink()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("acao", choices=("listar", "salvar"))
    parser.add_argument("dados", nargs="?")
    args = parser.parse_args()
    if args.acao == "listar":
        print(json.dumps(listing(), ensure_ascii=True))
    else:
        if not args.dados:
            raise ValueError("Seleção ausente.")
        save(json.loads(base64.b64decode(args.dados, validate=True).decode("utf-8")))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
