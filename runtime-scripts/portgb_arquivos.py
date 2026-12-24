"""Gravação local com recuperação quando o Windows impede renomear temporários."""
import os
import shutil
import hashlib

def replace_file(temp, target):
    try:
        os.replace(temp, target)
        return
    except PermissionError as error:
        if getattr(error, "winerror", None) != 32:
            raise
    # Alguns sistemas de arquivos permitem escrita e recusam renomeação.
    # O chamador impede alterações durante sessões de jogo.
    data = open(temp, "rb")
    try:
        payload = data.read()
    finally:
        data.close()
    if os.path.exists(target):
        with open(target, "r+b") as out:
            previous = out.read()
            try:
                out.seek(0)
                out.write(payload)
                out.truncate()
                out.flush()
            except OSError:
                out.seek(0)
                out.write(previous)
                out.truncate()
                raise
    else:
        with open(target, "xb") as out:
            out.write(payload)
    os.unlink(temp)

def move_file(source, target):
    try:
        os.rename(source, target)
        return
    except PermissionError as error:
        if getattr(error, "winerror", None) != 32:
            raise
    # Mantém a origem até que a cópia esteja completa.
    created = False
    try:
        with open(source, "rb") as src, open(target, "xb") as dst:
            created = True
            shutil.copyfileobj(src, dst)
            dst.flush()
            os.fsync(dst.fileno())
        def digest(path):
            with open(path, "rb") as stream:
                return hashlib.file_digest(stream, "sha256").digest()
        if digest(source) != digest(target):
            raise OSError("Cópia incompleta.")
        os.unlink(source)
    except OSError:
        if created and os.path.exists(target) and os.path.exists(source):
            os.unlink(target)
        raise
