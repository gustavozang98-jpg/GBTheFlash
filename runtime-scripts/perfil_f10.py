"""Perfil reversível. As escolhas explícitas do jogador têm prioridade."""
import configparser
import json
import os
from pathlib import Path
import re
import tempfile

# O perfil só preenche opções em Padrão. Resolução, modo de reconstrução,
# upscaler, geração de quadros e redes permanecem sob controle do jogador.
VALUES = {"ray_reconstruction": "on", "reflex": "on", "texture_detail": "full"}


def _write_atomic(path, data):
    fd, name = tempfile.mkstemp(prefix=path.name + ".", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as out:
            out.write(data)
        os.replace(name, path)
    finally:
        if os.path.exists(name):
            os.unlink(name)


def _read(path):
    raw = path.read_bytes()
    text = raw.decode("utf-8-sig")
    parser = configparser.ConfigParser(interpolation=None)
    parser.read_string(text)
    section = re.search(r"(?ms)^\[picture\][^\r\n]*\r?\n(.*?)(?=^\[|\Z)", text)
    if not section:
        raise ValueError("Seção picture ausente para o perfil F10.")
    return raw, text, parser, section


def _edit(text, section, changes):
    body = section[1]
    newline = "\r\n" if "\r\n" in text else "\n"
    for key, value in changes.items():
        pattern = rf"(?im)^{re.escape(key)}[ \t]*=[^\r\n]*(?:\r?\n|\Z)"
        replacement = "" if value is None else f"{key} = {value}{newline}"
        body, count = re.subn(pattern, lambda _: replacement, body)
        if count > 1:
            raise ValueError(f"Chave duplicada no perfil: {key}")
        if not count and value is not None:
            if body and not body.endswith("\n"):
                body += newline
            body += replacement
    return text[:section.start(1)] + body + text[section.end(1):]


def _save_text(path, raw, text, result):
    if result == text:
        return
    if path.read_bytes() != raw:
        raise RuntimeError("Configuração alterada durante a aplicação do perfil.")
    encoding = "utf-8-sig" if raw.startswith(b"\xef\xbb\xbf") else "utf-8"
    _write_atomic(path, result.encode(encoding))


def set_picture_value(path, key, value):
    raw, text, _, section = _read(path)
    _save_text(path, raw, text, _edit(text, section, {key: value}))


def apply(path: Path):
    raw, text, parser, section = _read(path)
    state = path.with_name("perfil-f10-estado.json")
    saved = json.loads(state.read_text(encoding="utf-8")) if state.exists() else {}
    enabled = parser.get("picture", "ps5_pro_profile", fallback="off").lower() == "on"
    active = saved.get("active", False)
    previous = saved.get("previous", {}) if active else {}
    applied = saved.get("applied", {}) if active else {}
    overrides = set(saved.get("overrides", [])) if active else set()
    owned = {}
    original = {}
    changes = {"profile_4k": None}

    # O perfil antigo trocava o modo nativo por Qualidade. Se o próprio
    # perfil ainda possui essa alteração, devolva a escolha anterior uma vez.
    if (active and saved.get("version", 1) < 2 and enabled
            and "resolution" not in applied and "upscaler_mode" not in overrides
            and previous.get("upscaler_mode") == "native"
            and applied.get("upscaler_mode") == "quality"
            and parser.get("picture", "upscaler_mode", fallback=None) == "quality"):
        changes["upscaler_mode"] = "native"

    for key, desired in VALUES.items():
        current = parser.get("picture", key, fallback=None)
        if key in overrides:
            continue
        if active and key in applied:
            if current != applied[key]:
                overrides.add(key)
                continue
            old = previous.get(key)
            # Migra o perfil antigo preservando uma escolha explícita anterior.
            if old is not None and old.lower() != "default":
                changes[key] = old
                overrides.add(key)
                continue
            if enabled:
                owned[key] = desired
                original[key] = old
                changes[key] = desired
            else:
                changes[key] = old
        elif enabled:
            if current is None or current.lower() == "default":
                original[key] = current
                owned[key] = desired
                changes[key] = desired
            else:
                overrides.add(key)

    result = _edit(text, section, changes)
    _save_text(path, raw, text, result)
    if enabled:
        data = json.dumps({"version": 2, "active": True, "previous": original,
                           "applied": owned, "overrides": sorted(overrides)}, indent=2)
        if not state.exists() or state.read_text(encoding="utf-8") != data:
            _write_atomic(state, data.encode("utf-8"))
    elif state.exists():
        state.unlink()
