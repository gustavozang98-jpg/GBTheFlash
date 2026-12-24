"""Monta a distribuição local do GBTheFlash a partir de builds e dependências licenciadas."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import struct
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MAGIC = b"GBTFSETUP0000001"
OPENNR_SHA256 = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed"

def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def copy_file(src, dst):
    if not src.is_file() or src.is_symlink():
        raise ValueError(f"Arquivo ausente ou link recusado: {src}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)

def copy_tree(src, dst):
    if not src.is_dir() or src.is_symlink():
        raise ValueError(f"Pasta ausente ou link recusado: {src}")
    for p in src.rglob("*"):
        if p.is_symlink() or getattr(p.lstat(), "st_file_attributes", 0) & 0x400:
            raise ValueError(f"Link recusado: {p}")
        if p.is_file():
            copy_file(p, dst / p.relative_to(src))

def zip_tree(src, target, prefix=""):
    with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED, compresslevel=6, allowZip64=True) as z:
        for p in sorted(src.rglob("*")):
            if p.is_file():
                z.write(p, (Path(prefix) / p.relative_to(src)).as_posix())

def main():
    a = argparse.ArgumentParser()
    for k in ("runtime-build", "launcher-build", "vendor-runtime", "python", "stub", "webview2-offline", "output"):
        a.add_argument("--" + k, required=True, type=Path)
    args = a.parse_args()
    output = args.output.resolve()
    if output.exists():
        raise SystemExit("A pasta de saída já existe. Use uma pasta nova.")
    runtime, launcher, vendor, python, stub = (p.resolve() for p in
        (args.runtime_build, args.launcher_build, args.vendor_runtime, args.python, args.stub))
    for p in (runtime / "gbtheflash.exe", launcher / "gbtheflash-launcher.exe", stub, python / "python.exe"):
        if not p.is_file(): raise SystemExit(f"Entrada ausente: {p}")
    webview = args.webview2_offline.resolve()
    if not webview.is_file() or webview.name != "MicrosoftEdgeWebView2RuntimeInstallerX64.exe":
        raise SystemExit("Informe o instalador offline oficial do WebView2 x64.")
    if not (runtime / "shader-replace").is_dir():
        raise SystemExit("Shaders integrados ausentes no build.")
    # O runtime só aceita esta versão de openNR. Falhar antes de criar a saída
    # evita publicar um instalador que mostra RR solicitado, porém inativo.
    nr = vendor / "dlss-nr-compat" / "nvngx_dlssnr.dll"
    if not nr.is_file() or digest(nr) != OPENNR_SHA256:
        raise SystemExit(f"openNR ausente ou com SHA-256 incompatível: {nr}")
    for name in ("D3D12", "dlss", "fsr", "streamline", "xess"):
        if not (vendor / name).is_dir():
            raise SystemExit(f"Pasta de runtime ausente: {vendor / name}")
    for name in ("SDL3.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"):
        if not (vendor / name).is_file():
            raise SystemExit(f"Arquivo de runtime ausente: {vendor / name}")
    output.mkdir(parents=True)
    stage = output / "GBTheFlash"
    bin = stage / "bin"
    bin.mkdir(parents=True)
    copy_file(launcher / "gbtheflash-launcher.exe", stage / "GBTheFlash.exe")
    copy_file(ROOT / "launcher/src-tauri/icons/icon.ico", stage / "GBTheFlash.ico")
    copy_file(runtime / "gbtheflash.exe", bin / "gbtheflash-runtime.exe")
    runtime_hash = digest(bin / "gbtheflash-runtime.exe")
    (bin / "runtime.sha256").write_text(runtime_hash + "\n", encoding="ascii")
    (bin / "portgb-save-runtime.sha256").write_text(runtime_hash + "\n", encoding="ascii")
    copy_tree(runtime / "shader-replace", bin / "shader-replace")
    for name in ("D3D12", "dlss", "fsr", "streamline", "xess"):
        copy_tree(vendor / name, bin / name)
    copy_file(nr, bin / "dlss-nr-compat/nvngx_dlssnr.dll")
    copy_file(ROOT / "distribution/uw-options.ini", bin / "ultrawide/uw-options.ini")
    for name in ("SDL3.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"):
        copy_file(vendor / name, bin / name)
    for name in ['ViceHook.dll', 'ViceHook.ini', 'vise-bundle.json', 'vise.ini', 'vise_core.dll', 'xinput1_4.dll', 'd3dcompiler_47.dll', 'mfg/MFGUnlocker.dll', 'mfg/README.md', 'LICENSE-LivelyNPCs.txt']:
        copy_file(vendor / name, bin / name)
    copy_tree(python, bin / "python")
    for p in (ROOT / "runtime-scripts").glob("*.py"):
        copy_file(p, bin / p.name)
    copy_file(ROOT / "launcher/src/schema-f10.json", bin / "schema-f10.json")
    defaults = ROOT / "distribution/defaults"
    settings = stage / "data/7952987A/settings.ini"
    settings.parent.mkdir(parents=True)
    copy_file(defaults / "settings.ini", settings)
    copy_file(defaults / "gbtheflash.ini", stage / "gbtheflash.ini")
    copy_file(defaults / "options.ini", stage / "options.ini")
    copy_file(defaults / "mods-portgb.json", bin / "mods-portgb.json")
    copy_file(defaults / "mod-configuracoes.json", bin / "mod-configuracoes.json")
    copy_file(defaults / "perfil-preferido.json", bin / "perfil-preferido.json")
    copy_tree(defaults / "mods", bin)
    copy_file(defaults / "bindings.ini", stage / "bindings.ini")
    copy_file(defaults / "controls.ini", stage / "controls.ini")
    copy_file(defaults / "portgb.ini", stage / "portgb.ini")
    copy_file(defaults / "viscord-pt-br.ini", stage / "viscord-pt-br.ini")
    copy_file(ROOT / "engine/LICENSE", stage / "licenses/GBTheFlash-GPL.txt")
    copy_file(ROOT / "launcher/LICENSE", stage / "licenses/GBTheFlash-Launcher-GPL.txt")
    copy_file(ROOT / "launcher/src/fonts/OFL.txt", stage / "licenses/Archivo-OFL.txt")
    copy_file(ROOT / "distribution/THIRD_PARTY.md", stage / "licenses/THIRD_PARTY.md")
    copy_file(webview, stage / "prerequisitos" / webview.name)
    full = output / "GBTheFlash-Completo.zip"
    zip_tree(stage, full, "GBTheFlash")
    payload = output / "payload.tmp.zip"
    zip_tree(stage, payload)
    setup = output / "GBTheFlash-Instalador.exe"
    shutil.copy2(stub, setup)
    size = payload.stat().st_size
    with setup.open("ab") as out, payload.open("rb") as src:
        shutil.copyfileobj(src, out)
        out.write(MAGIC + struct.pack("<q", size) + bytes.fromhex(digest(payload)))
    payload.unlink()
    for p in (full, setup):
        print(p.name, p.stat().st_size, digest(p))
if __name__ == "__main__":
    main()
