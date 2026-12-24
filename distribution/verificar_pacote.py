"""Verifica os dois artefatos de distribuição sem iniciar o jogo."""
import argparse
import hashlib
from pathlib import Path
import struct
import zipfile

MAGIC = b"GBTFSETUP0000001"
OPENNR_SHA256 = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed"
REQUIRED = {
    'bin/profiles/1.0.2.1.json', 'bin/profiles/natives.1.0.2.1.json',
    'portgb.ini', 'GBTheFlash.ico', 'bin/ViceHook.dll', 'bin/ViceHook.ini', 'bin/vise-bundle.json', 'bin/vise.ini', 'bin/vise_core.dll', 'bin/xinput1_4.dll', 'bin/d3dcompiler_47.dll', 'bin/mfg/MFGUnlocker.dll', 'bin/mfg/README.md', 'bin/LICENSE-LivelyNPCs.txt',
    "GBTheFlash.exe", "bindings.ini", "controls.ini", "gbtheflash.ini", "options.ini", "gbtheflash.ini",
    "viscord-pt-br.ini",
    "data/7952987A/settings.ini", "bin/gbtheflash-runtime.exe", "bin/runtime.sha256",
    "bin/portgb-save-runtime.sha256",
    "bin/python/python.exe", "bin/iniciar.py", "bin/perfil_f10.py", "bin/perfil_fidelidade.py",
    "bin/launcher_api.py", "bin/portgb_arquivos.py", "bin/gerenciar_mods.py",
    "bin/perfis_saves.py", "bin/perfil_preferido.py", "bin/controles_launcher.py",
    "bin/mod_configuracoes.py", "bin/mod-configuracoes.json", "bin/perfil-preferido.json",
    "bin/mod_f10.py", "bin/schema-f10.json",
    "bin/mods-portgb.json",
    "bin/plugins/portgb-vise-keys.asi", "bin/plugins/Viscord.asi", "bin/plugins/Viscord.ini",
    "bin/plugins/vise-luau.asi",
    "bin/plugins/vise-menu.asi", "bin/plugins/vise-textures.asi", "bin/plugins/vise-vfs.asi",
    "bin/plugins/Dismemberment.asi", "bin/plugins/spotify_phone.asi", "bin/plugins/vi_radio.asi",
    "bin/scripts/ProneLab.luau", "bin/scripts/portgb_cidade_viva.luau",
    "bin/scripts/portgb_living_traffic.luau", "bin/scripts/portgb_population.luau",
    "bin/scripts/portgb_random_weather.luau", "bin/scripts/spotify_phone.luau",
    "bin/mods/BriansMarina.dll", "bin/mods/BriansMarina/stream/clients/marina/client.ini",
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
        if z.read(prefix + "bin/portgb-save-runtime.sha256").decode("ascii").strip() != runtime_hash:
            raise ValueError("Os perfis de jogada não correspondem ao runtime empacotado.")
        import json
        with z.open(prefix + "bin/perfil-preferido.json") as f:
            preferred = json.load(f)
        preferred_files = preferred.get("files", {})
        if preferred.get("version") != 1 or not all(
            key in preferred_files
            for key in ("picture", "startup", "options", "bindings", "controls", "mod_settings", "menu_settings")
        ):
            raise ValueError("Perfil padrão de configurações incompleto.")
        for key, packaged in (("picture", "data/7952987A/settings.ini"),
                              ("startup", "gbtheflash.ini"), ("options", "options.ini"),
                              ("bindings", "bindings.ini"), ("controls", "controls.ini"),
                              ("mod_settings", "bin/mod-configuracoes.json"),
                              ("menu_settings", "bin/plugins/vise-menu-settings.json")):
            if preferred_files[key].lstrip("\ufeff") != z.read(prefix + packaged).decode("utf-8-sig"):
                raise ValueError(f"Perfil padrão diverge do arquivo empacotado: {key}.")
        if any(name.startswith(("data/7952987A/saves/", "data/7952987A/perfis-jogadas/"))
               for name in entries):
            raise ValueError("O pacote deve começar sem arquivos de jogada.")
        with z.open(prefix + "bin/mods-portgb.json") as f:
            defaults = json.load(f)
        expected_mods = {
            "prone": True, "cidade-viva": True, "living-traffic": True,
            "viscord": True, "brians-marina": True, "spotify": True, "weather": True,
            "dismemberment": True, "menu": True,
        }
        if defaults != expected_mods:
            raise ValueError("Seleção padrão dos mods não corresponde ao perfil PortGB.")
        if json.loads(preferred_files.get("mods", "{}")) != defaults:
            raise ValueError("Seleção padrão dos mods diverge do perfil de restauração.")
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
