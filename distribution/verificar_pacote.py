"""Verifica os dois artefatos de distribuição sem iniciar o jogo."""
import argparse
import hashlib
from pathlib import Path
import struct
import zipfile

MAGIC = b"GBTFSETUP0000001"
OPENNR_SHA256 = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed"
REQUIRED = {
    "GBTheFlash.exe", "bindings.ini", "gbtheflash.ini", "options.ini",
    "data/7952987A/settings.ini", "bin/gbtheflash-runtime.exe", "bin/runtime.sha256",
    "bin/python/python.exe", "bin/iniciar.py", "bin/perfil_f10.py", "bin/perfil_fidelidade.py",
    "bin/launcher_api.py", "bin/portgb_arquivos.py", "bin/gerenciar_mods.py",
    "bin/perfis_saves.py", "bin/perfil_preferido.py", "bin/controles_launcher.py",
    "bin/mod_configuracoes.py",
    "bin/mod_f10.py", "bin/schema-f10.json",
    "bin/sessao_job.py", "bin/sessao_processos.py", "bin/ultrawide/uw-options.ini",
    "bin/dlss-nr-compat/nvngx_dlssnr.dll", "bin/SDL3.dll", "bin/msvcp140.dll",
    "bin/vcruntime140.dll", "bin/vcruntime140_1.dll",
    "prerequisitos/MicrosoftEdgeWebView2RuntimeInstallerX64.exe",
    "licenses/GBTheFlash-GPL.txt", "licenses/GBTheFlash-Launcher-GPL.txt",
    "licenses/Archivo-OFL.txt", "licenses/THIRD_PARTY.md",
}


def file_hash(stream, count=None):
    h = hashlib.sha256()
    while count is None or count > 0:
        block = stream.read(1024 * 1024 if count is None else min(count, 1024 * 1024))
        if not block:
            if count:
                raise ValueError("Dados truncados.")
            break
        h.update(block)
        if count is not None:
            count -= len(block)
    return h.hexdigest()


def inspect_zip(path, prefix):
    with zipfile.ZipFile(path) as z:
        entries = {}
        for item in z.infolist():
            if item.is_dir():
                continue
            if not item.filename.startswith(prefix):
                raise ValueError(f"Entrada fora do prefixo: {item.filename}")
            name = item.filename[len(prefix):]
            if name in entries or ".." in name.split("/"):
                raise ValueError(f"Entrada inválida: {name}")
            entries[name] = (item.CRC, item.file_size)
        missing = REQUIRED - entries.keys()
        for folder in ("bin/D3D12/", "bin/dlss/", "bin/fsr/", "bin/streamline/", "bin/xess/", "bin/shader-replace/"):
            if not any(n.startswith(folder) for n in entries):
                missing.add(folder)
        if missing:
            raise ValueError(f"Itens ausentes: {sorted(missing)}")
        bad = z.testzip()
        if bad:
            raise ValueError(f"CRC inválido: {bad}")
        with z.open(prefix + "bin/gbtheflash-runtime.exe") as f:
            runtime_hash = file_hash(f)
        if z.read(prefix + "bin/runtime.sha256").decode("ascii").strip() != runtime_hash:
            raise ValueError("SHA-256 do runtime inválido.")
        with z.open(prefix + "bin/dlss-nr-compat/nvngx_dlssnr.dll") as f:
            if file_hash(f) != OPENNR_SHA256:
                raise ValueError("SHA-256 de openNR inválido.")
        return entries


def main():
    p = argparse.ArgumentParser()
    p.add_argument("directory", type=Path)
    a = p.parse_args().directory
    setup = a / "GBTheFlash-Instalador.exe"
    with setup.open("rb") as f:
        f.seek(-len(MAGIC) - 8 - 32, 2)
        footer = f.read()
        if footer[:len(MAGIC)] != MAGIC:
            raise ValueError("Rodapé do instalador inválido.")
        size = struct.unpack("<q", footer[len(MAGIC):len(MAGIC) + 8])[0]
        if size <= 0 or size > setup.stat().st_size - len(footer):
            raise ValueError("Tamanho do conteúdo inválido.")
        f.seek(-len(footer) - size, 2)
        if file_hash(f, size) != footer[-32:].hex():
            raise ValueError("SHA-256 do conteúdo do instalador inválido.")
    manual = inspect_zip(a / "GBTheFlash-Completo.zip", "GBTheFlash/")
    embedded = inspect_zip(setup, "")
    if manual != embedded:
        raise ValueError("O ZIP e o instalador contêm arquivos diferentes.")
    print(f"OK: {len(manual)} arquivos, CRC, hashes e conteúdo dos dois pacotes conferidos.")


if __name__ == "__main__":
    main()
