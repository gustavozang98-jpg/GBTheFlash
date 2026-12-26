"""Valida os pacotes e gera o arquivo de fontes da mesma árvore."""
import hashlib
from pathlib import Path
import sys
import subprocess
import zipfile

root = Path(__file__).resolve().parents[1]
out = Path(sys.argv[1]).resolve()
subprocess.run([sys.executable, root / "distribution/verificar_pacote.py", out], check=True)
subprocess.run([sys.executable, root / "distribution/testar_geracao.py", out / "GBTheFlash"], check=True)
manual = out / "GBTheFlash-Completo.zip"
with zipfile.ZipFile(manual) as package:
    for src, dst in [
        ("launcher/src-tauri/icons/icon.ico", "GBTheFlash.ico"),
        ("launcher/src/schema-f10.json", "bin/schema-f10.json"),
        ("distribution/defaults/perfil-preferido.json", "bin/perfil-preferido.json"),
        (".build/runtime/release/gbtheflash.exe", "bin/gbtheflash-runtime.exe"),
        (".build/launcher/release/gbtheflash-launcher.exe", "GBTheFlash.exe"),
    ]:
        if (root / src).read_bytes() != package.read("GBTheFlash/" + dst):
            raise ValueError(dst)

archive = out / "GBTheFlash-Fontes.zip"
skip = {"target", "node_modules", ".pnpm-store", "__pycache__", ".git"}
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
    for name in ["README.md", "LICENSE", ".gitignore", "distribution", "engine", "launcher", "runtime-scripts"]:
        base = root / name
        for p in sorted(base.rglob("*")) if base.is_dir() else [base]:
            rel = p.relative_to(root)
            if skip.intersection(rel.parts) or rel.as_posix().startswith(("launcher/dist/", "launcher/src-tauri/gen/")):
                continue
            if p.is_file() and p.suffix.lower() not in {".log", ".pyc", ".tmp", ".bak"}:
                z.write(p, rel.as_posix())
with zipfile.ZipFile(archive) as z:
    if z.testzip():
        raise ValueError("Falha no ZIP de fontes")
    print(len(z.namelist()), "arquivos de fontes")
with (out / "SHA256SUMS.txt").open("w", encoding="ascii") as sums:
    for p in [manual, out / "GBTheFlash-Instalador.exe", archive]:
        with p.open("rb") as f:
            print(hashlib.file_digest(f, "sha256").hexdigest(), p.name, sep="  ", file=sums)
