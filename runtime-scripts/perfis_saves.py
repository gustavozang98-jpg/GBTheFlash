"""Perfis de jogada isolados e cópias locais verificadas."""
from pathlib import Path
from datetime import datetime, timezone
import hashlib
import json
import os
import re
import shutil
import stat
import uuid
from functools import lru_cache

ROOT = Path(__file__).resolve().parent.parent
TITLE = ROOT / "data/7952987A"
PROFILES = TITLE / "perfis-jogadas"
SELECTION = ROOT / "bin/jogada-selecionada.json"
BACKUPS = ROOT / "lixo/arquivos/saves"
ID = re.compile(r"[0-9a-f]{32}\Z")


@lru_cache(maxsize=8)
def _file_digest(path, size, mtime):
    return digest(Path(path))


def runtime_supported(staged=True):
    """O marcador corresponde ao executável que usará os perfis."""
    marker = ROOT / "bin/portgb-save-runtime.sha256"
    if not marker.is_file():
        return False
    expected = marker.read_text(encoding="ascii").strip()
    if not re.fullmatch(r"[0-9a-f]{64}", expected):
        return False
    for name in (("gbtheflash-runtime.exe", "gbtheflash-runtime.new") if staged else ("gbtheflash-runtime.exe",)):
        path = ROOT / "bin" / name
        if path.is_file():
            meta = path.stat()
            if _file_digest(str(path), meta.st_size, meta.st_mtime_ns) == expected:
                return True
    return False


def regular(path, directory=False):
    try:
        meta = path.lstat()
    except FileNotFoundError:
        return False
    if stat.S_ISLNK(meta.st_mode) or getattr(meta, "st_file_attributes", 0) & 0x400:
        raise ValueError("Link ou ponto de nova análise não permitido: " + str(path))
    if not (stat.S_ISDIR(meta.st_mode) if directory else stat.S_ISREG(meta.st_mode)):
        raise ValueError("Tipo de arquivo inesperado: " + str(path))
    return True


def tree(path):
    """Inventário sem seguir links. O conteúdo dos saves permanece opaco."""
    if not regular(path, True):
        return {}
    result = {}
    def visit(folder):
        for entry in sorted(folder.iterdir()):
            if regular(entry, True) if entry.is_dir() else regular(entry):
                if entry.is_dir():
                    visit(entry)
                else:
                    st = entry.stat()
                    result[entry.relative_to(path).as_posix()] = (st.st_size, st.st_mtime_ns)
    visit(path)
    return result


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def snapshot(source, destination):
    """Publica só após conferir cópia e inventário. Não altera a origem."""
    before = tree(source)
    if not before:
        raise ValueError("Nenhum arquivo de save encontrado para copiar.")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.mkdir(exist_ok=False)
    hashes = {}
    try:
        for name in before:
            src, dst = source / name, destination / "saves" / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            regular(src)
            shutil.copy2(src, dst)
            hashes[name] = digest(dst)
            if hashes[name] != digest(src):
                raise OSError("O save mudou durante a cópia: " + name)
        if tree(source) != before:
            raise OSError("O save mudou durante a cópia.")
        record = {"version": 1, "created": datetime.now(timezone.utc).isoformat(),
                  "source": str(source), "sha256": hashes}
        (destination / "backup.json").write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    except Exception:
        # Uma cópia incompleta é preservada para inspeção, jamais selecionada.
        raise
    return destination


def backup(source=None, reason="manual"):
    source = source or TITLE / "saves"
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    return snapshot(source, BACKUPS / (stamp + "-" + reason + "-" + uuid.uuid4().hex[:8]))


def backup_all(reason="antes-mods"):
    """Preserva todas as jogadas antes de alterar a seleção global de mods."""
    copies = []
    for item in listing()["items"]:
        source = save_root(item["id"])
        if item["files"]:
            copies.append(backup(source, reason))
    return copies


def selected():
    if not SELECTION.exists():
        return "original"
    value = json.loads(SELECTION.read_text(encoding="utf-8"))["id"]
    if value == "original":
        return value
    if not isinstance(value, str) or not ID.fullmatch(value):
        raise ValueError("Seleção de jogada inválida.")
    profile(value)
    return value


def recover_missing_selection():
    """Desfaz uma seleção inválida, preservando a seleção e os backups anteriores."""
    if not regular(SELECTION):
        return None
    identifier = json.loads(SELECTION.read_text(encoding="utf-8")).get("id")
    if not isinstance(identifier, str) or not ID.fullmatch(identifier):
        return None
    destination = PROFILES / identifier
    if regular(PROFILES, True) and regular(destination, True):
        try:
            profile(identifier)
            return None
        except ValueError:
            pass
    archive = BACKUPS.parent / "selecoes-saves"
    archive.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    copy = archive / (stamp + "-selecao-ausente-" + uuid.uuid4().hex[:8] + ".json")
    shutil.copy2(SELECTION, copy)
    if digest(copy) != digest(SELECTION):
        raise OSError("Falha ao preservar a seleção anterior.")
    select("original")
    return copy


def profile(identifier):
    if not isinstance(identifier, str) or not ID.fullmatch(identifier):
        raise ValueError("Identificador de jogada inválido.")
    path = PROFILES / identifier
    if not regular(PROFILES, True) or not regular(path, True) or not regular(path / "perfil.json"):
        raise ValueError("Jogada não encontrada.")
    data = json.loads((path / "perfil.json").read_text(encoding="utf-8"))
    if data.get("id") != identifier or not regular(path / "saves", True):
        raise ValueError("Jogada incompleta.")
    return data


def save_root(identifier):
    if identifier == "original":
        return TITLE / "saves"
    profile(identifier)
    return PROFILES / identifier / "saves"


def listing():
    current = selected()
    items = [{"id": "original", "name": "Jogada original", "files": len(tree(TITLE / "saves"))}]
    if regular(PROFILES, True):
        for path in sorted(PROFILES.iterdir()):
            if ID.fullmatch(path.name):
                try:
                    data = profile(path.name)
                except ValueError:
                    continue  # Uma pasta incompleta permanece preservada no disco.
                items.append({"id": path.name, "name": data["name"], "files": len(tree(path / "saves"))})
    return {"selected": current, "items": items, "supported": runtime_supported()}


def select(identifier):
    save_root(identifier)
    SELECTION.parent.mkdir(parents=True, exist_ok=True)
    temp = SELECTION.with_name(SELECTION.name + "." + uuid.uuid4().hex + ".tmp")
    try:
        temp.write_text(json.dumps({"id": identifier}) + "\n", encoding="utf-8")
        os.replace(temp, SELECTION)
    finally:
        temp.unlink(missing_ok=True)


def delete_profile(identifier, confirmation):
    """Retira uma jogada da lista e conserva seus arquivos em um arquivo local."""
    if not isinstance(identifier, str) or confirmation != identifier:
        raise ValueError("Confirme a jogada que deseja apagar.")
    source = save_root(identifier)
    if not regular(source, True):
        raise ValueError("A pasta desta jogada não existe.")
    files = tree(source)
    if identifier == "original" and not files:
        raise ValueError("A jogada original já está vazia.")
    archive = ROOT / "lixo/arquivos/jogadas-excluidas" / (
        datetime.now().strftime("%Y%m%d-%H%M%S-%f") + "-" + uuid.uuid4().hex[:8])
    archive.mkdir(parents=True, exist_ok=False)
    if files:
        snapshot(source, archive / "copia-verificada")
    moving = source if identifier == "original" else PROFILES / identifier
    tree(moving)  # Confere também os metadados do perfil antes da movimentação.
    target = archive / "arquivado"
    was_selected = selected() == identifier
    if was_selected and identifier != "original":
        select("original")
    try:
        os.replace(moving, target)
        if identifier == "original":
            source.mkdir(parents=True, exist_ok=False)
        if files:
            expected = json.loads((archive / "copia-verificada/backup.json").read_text(encoding="utf-8"))["sha256"]
            archived_saves = target if identifier == "original" else target / "saves"
            if {name: digest(archived_saves / name) for name in tree(archived_saves)} != expected:
                raise OSError("A jogada arquivada não passou na verificação.")
        (archive / "jogada.json").write_text(json.dumps({"id": identifier, "origem": str(moving)},
            ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    except Exception:
        if target.exists() and not moving.exists():
            os.replace(target, moving)
        elif target.exists() and identifier == "original" and moving.is_dir() and not any(moving.iterdir()):
            moving.rmdir()
            os.replace(target, moving)
        if was_selected and identifier != "original" and moving.exists():
            select(identifier)
        raise
    return archive


def create(name, copy_from=None):
    if not isinstance(name, str) or not 1 <= len(name.strip()) <= 60 or any(ord(c) < 32 for c in name):
        raise ValueError("Informe um nome de 1 a 60 caracteres.")
    source = save_root(copy_from) if copy_from is not None else None
    identifier = uuid.uuid4().hex
    path = PROFILES / identifier
    path.mkdir(parents=True, exist_ok=False)
    try:
        if source is not None:
            snapshot(source, path / "copia-verificada")
            (path / "copia-verificada" / "saves").rename(path / "saves")
        else:
            (path / "saves").mkdir()
        (path / "perfil.json").write_text(json.dumps({"id": identifier, "name": name.strip()},
            ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    except Exception:
        # Não apaga a cópia parcial e não muda a seleção.
        raise
    return identifier


def import_save(name, folder):
    """Copia um contêiner de saves compatível para uma jogada independente."""
    if not isinstance(name, str) or not 1 <= len(name.strip()) <= 60 or any(ord(c) < 32 for c in name):
        raise ValueError("Informe um nome de 1 a 60 caracteres.")
    source = Path(folder)
    if not source.is_absolute() or not regular(source, True):
        raise ValueError("Selecione a pasta de saves do outro port.")
    if (source / "saves").is_dir():
        source = source / "saves"
    if source.name.lower() == "0009000000000001":
        source = source.parent
    if not regular(source / "0009000000000001", True):
        raise ValueError("A pasta deve conter 0009000000000001, ou uma subpasta saves que o contenha.")
    files = tree(source)
    parts = [Path(key).parts for key in files]
    has_save = any(len(p) >= 5 and p[-1] == "0" and
                   any(part.lower().startswith(("sarc", "player~")) for part in p[:-2]) for p in parts)
    if not has_save:
        raise ValueError("Nenhum contêiner SARC ou Player compatível foi encontrado nessa pasta.")
    identifier = uuid.uuid4().hex
    PROFILES.mkdir(parents=True, exist_ok=True)
    staging = PROFILES / (".importacao-" + uuid.uuid4().hex)
    snapshot(source, staging)
    (staging / "perfil.json").write_text(json.dumps({"id": identifier, "name": name.strip()},
        ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    staging.rename(PROFILES / identifier)
    return identifier
