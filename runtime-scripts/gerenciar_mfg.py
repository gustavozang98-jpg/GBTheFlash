"""Instala e verifica a versão fixada do MFG Unlocker usada pelo PortGB."""

import argparse
import hashlib
import io
import os
from pathlib import Path
import struct
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent / "mfg"
DLL = ROOT / "MFGUnlocker.dll"
URL = "https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip"
ZIP_SHA = "004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222"
DLL_SHA = "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c"
LIMIT = 64 << 20


def digest(data):
    return hashlib.sha256(data).hexdigest()


def validate_dll(data):
    if not 64 <= len(data) <= LIMIT or data[:2] != b"MZ":
        raise ValueError("DLL inválida")
    offset = struct.unpack_from("<I", data, 0x3C)[0]
    if offset + 24 > len(data) or data[offset:offset + 4] != b"PE\0\0":
        raise ValueError("Cabeçalho PE inválido")
    machine = struct.unpack_from("<H", data, offset + 4)[0]
    characteristics = struct.unpack_from("<H", data, offset + 22)[0]
    if machine != 0x8664 or not characteristics & 0x2000 or digest(data) != DLL_SHA:
        raise ValueError("DLL x64 ou SHA-256 inválido")


def verified_path():
    try:
        if DLL.stat().st_size > LIMIT:
            return None
        validate_dll(DLL.read_bytes())
        return DLL
    except (OSError, ValueError, struct.error):
        return None


def requested(mode, generator, multiplier, safe=False):
    if safe or mode.strip().lower() == "off":
        return False
    if mode.strip().lower() == "on":
        return True
    if mode.strip().lower() != "auto":
        return False
    return generator.strip().lower() in ("default", "dlss") and multiplier.strip().lower() in ("3x", "4x", "5x", "6x")


def install():
    request = urllib.request.Request(URL, headers={"User-Agent": "PortGB-MFG-Installer/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        archive = response.read(LIMIT + 1)
    if len(archive) > LIMIT or digest(archive) != ZIP_SHA:
        raise ValueError("SHA-256 do ZIP inválido")
    with zipfile.ZipFile(io.BytesIO(archive)) as source:
        matches = [item for item in source.infolist()
                   if item.filename.replace("\\", "/").split("/")[-1].lower() == "mfgunlocker.dll"]
        if len(matches) != 1 or not 0 < matches[0].file_size <= LIMIT:
            raise ValueError("O ZIP deve conter uma única MFGUnlocker.dll")
        with source.open(matches[0]) as stream:
            data = stream.read(LIMIT + 1)
    validate_dll(data)
    ROOT.mkdir(parents=True, exist_ok=True)
    temporary = DLL.with_suffix(".tmp")
    temporary.write_bytes(data)
    os.replace(temporary, DLL)
    return DLL


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", action="store_true")
    args = parser.parse_args()
    print(install() if args.install else (verified_path() or "MFG Unlocker ausente ou inválido"))
