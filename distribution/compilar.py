"""Compila o código e prepara os pacotes para Windows."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]

def main():
    p = argparse.ArgumentParser()
    for key in ("vendor-runtime", "python", "webview2-offline", "output"):
        p.add_argument("--" + key, required=True, type=Path)
    a = p.parse_args()
    build = ROOT / ".build"
    build.mkdir(exist_ok=True)
    def run(args, cwd, env=None):
        subprocess.run([str(x) for x in args], cwd=cwd, env=env, check=True)
    def cargo_env(target):
        return dict(os.environ, CARGO_TARGET_DIR=str(target))
    run(["cargo", "+1.98.1", "build", "--locked", "--release", "-p", "gbtheflash", "--bin", "gbtheflash"],
        ROOT / "engine", cargo_env(build / "runtime"))
    pnpm = shutil.which("pnpm")
    if not pnpm: raise SystemExit("pnpm ausente.")
    launcher = ROOT / "launcher"
    tools = (launcher / "node_modules/.bin/vite.cmd",
             launcher / "node_modules/.bin/tsc.cmd",
             launcher / "node_modules/.bin/tauri.cmd")
    if not all(tool.is_file() for tool in tools):
        run(["cmd.exe", "/d", "/c", pnpm, "install", "--frozen-lockfile"], launcher)
    run(["cmd.exe", "/d", "/c", tools[1], "--noEmit"], launcher)
    run(["cmd.exe", "/d", "/c", tools[0], "build", "--configLoader", "native"], launcher)
    run(["cargo", "+1.98.1", "build", "--locked", "--release", "--features", "custom-protocol"],
        ROOT / "launcher/src-tauri", cargo_env(build / "launcher"))
    csc = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    stub = build / "Installer.exe"
    run([csc, "/nologo", "/target:winexe", "/platform:x64", "/codepage:65001",
         "/reference:System.Windows.Forms.dll", "/reference:System.Drawing.dll",
         "/reference:System.IO.Compression.dll", "/reference:System.IO.Compression.FileSystem.dll", "/out:" + str(stub),
         "/resource:" + str(ROOT / "launcher/public/brand/flash-original.png") + ",GBTheFlash.Mark.png",
         "/resource:" + str(ROOT / "launcher/public/brand/gbtheflash-speedster-v1.png") + ",GBTheFlash.Speedster.png",
         "/resource:" + str(ROOT / "distribution/assets/velocista-corrida-v1.png") + ",GBTheFlash.RunCycle.png",
         "/win32icon:" + str(ROOT / "launcher/src-tauri/icons/icon.ico"),
         ROOT / "distribution/Installer.cs", ROOT / "distribution/InstallerVisual.cs",
         ROOT / "distribution/InstallerUi.cs"], ROOT)
    run([sys.executable, ROOT / "distribution/empacotar.py",
         "--runtime-build", build / "runtime/release", "--launcher-build", build / "launcher/release",
         "--vendor-runtime", a.vendor_runtime.resolve(), "--python", a.python.resolve(),
         "--stub", stub, "--webview2-offline", a.webview2_offline.resolve(), "--output", a.output.resolve()], ROOT)

    run([sys.executable, ROOT / "distribution/finalizar.py", a.output.resolve()], ROOT)

if __name__ == "__main__":
    main()
