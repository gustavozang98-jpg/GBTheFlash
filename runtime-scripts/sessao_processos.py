"""Identifica sessões desta instalação no Windows e permite encerrar resíduos confirmados."""
import ctypes
from ctypes import wintypes as w
import os
from pathlib import Path
import sys
import time

NAMES = {'gbtheflash-runtime.exe', 'gbtheflash-runtime-admin.exe', 'game_scarlett_master.exe'}


def normalized(path):
    return os.path.normcase(os.path.realpath(path))


def belongs(path, base, game):
    if not path: return False
    p = Path(path)
    return (p.name.lower() in NAMES - {'game_scarlett_master.exe'} and
            normalized(p.parent) == normalized(Path(base) / 'bin')) or (
            bool(game) and normalized(p) == normalized(game))


def api():
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    k.CreateToolhelp32Snapshot.argtypes = [w.DWORD, w.DWORD]; k.CreateToolhelp32Snapshot.restype = w.HANDLE
    k.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]; k.OpenProcess.restype = w.HANDLE
    k.QueryFullProcessImageNameW.argtypes = [w.HANDLE, w.DWORD, w.LPWSTR, ctypes.POINTER(w.DWORD)]
    k.CloseHandle.argtypes = [w.HANDLE]
    k.GetProcessTimes.argtypes = [w.HANDLE] + [ctypes.POINTER(w.FILETIME)] * 4
    k.TerminateProcess.argtypes = [w.HANDLE, w.UINT]
    k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
    return k


def image(k, handle):
    buf = ctypes.create_unicode_buffer(32768); size = w.DWORD(len(buf))
    if not k.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)): return None
    return buf.value


def visible_pids():
    u = ctypes.WinDLL('user32', use_last_error=True)
    cb = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    u.GetWindowThreadProcessId.argtypes = [w.HWND, ctypes.POINTER(w.DWORD)]
    u.IsWindowVisible.argtypes = [w.HWND]
    u.EnumWindows.argtypes = [cb, w.LPARAM]
    pids = set()
    @cb
    def visit(hwnd, _):
        if u.IsWindowVisible(hwnd):
            pid = w.DWORD(); u.GetWindowThreadProcessId(hwnd, ctypes.byref(pid)); pids.add(pid.value)
        return True
    if not u.EnumWindows(visit, 0): raise ctypes.WinError(ctypes.get_last_error())
    return pids


def sessions(base, game):
    k = api()
    class Entry(ctypes.Structure):
        _fields_ = [('size', w.DWORD), ('usage', w.DWORD), ('pid', w.DWORD), ('heap', ctypes.c_size_t),
                    ('module', w.DWORD), ('threads', w.DWORD), ('parent', w.DWORD),
                    ('priority', w.LONG), ('flags', w.DWORD), ('name', w.WCHAR * 260)]
    k.Process32FirstW.argtypes = k.Process32NextW.argtypes = [w.HANDLE, ctypes.POINTER(Entry)]
    snap = k.CreateToolhelp32Snapshot(2, 0)
    if snap == ctypes.c_void_p(-1).value: raise ctypes.WinError(ctypes.get_last_error())
    found = []
    try:
        entry = Entry(); entry.size = ctypes.sizeof(entry)
        valid = k.Process32FirstW(snap, ctypes.byref(entry))
        if not valid: raise ctypes.WinError(ctypes.get_last_error())
        while valid:
            if entry.name.lower() in NAMES:
                handle = k.OpenProcess(0x1000, False, entry.pid)
                if handle:
                    try:
                        path = image(k, handle)
                        if belongs(path, base, game): found.append({'pid': entry.pid, 'path': path})
                    finally: k.CloseHandle(handle)
            valid = k.Process32NextW(snap, ctypes.byref(entry))
        error = ctypes.get_last_error()
        if error != 18: raise ctypes.WinError(error)
    finally: k.CloseHandle(snap)
    try: visible = visible_pids() if found else set()
    except OSError: visible = None  # Sem acesso à área de trabalho, não presumir ausência de janela.
    for item in found: item['visible'] = None if visible is None else item['pid'] in visible
    return found


def close_residual(pid, base, game):
    """Só chamar após confirmação explícita. Revalida o processo pelo handle."""
    k = api()
    handle = k.OpenProcess(0x1000 | 0x0001 | 0x00100000, False, pid)
    if not handle: raise ctypes.WinError(ctypes.get_last_error())
    try:
        path = image(k, handle)
        if not belongs(path, base, game): raise ValueError('O processo não pertence mais a esta instalação.')
        if pid in visible_pids(): raise ValueError('O processo tem janela visível. Feche a sessão normalmente.')
        times = [w.FILETIME() for _ in range(4)]
        if not k.GetProcessTimes(handle, *(ctypes.byref(t) for t in times)): raise ctypes.WinError(ctypes.get_last_error())
        created = ((times[0].dwHighDateTime << 32) | times[0].dwLowDateTime) / 10_000_000
        if time.time() + 11644473600 - created < 30: raise ValueError('A sessão ainda está iniciando. Aguarde antes de encerrar.')
        if not k.TerminateProcess(handle, 1): raise ctypes.WinError(ctypes.get_last_error())
        if k.WaitForSingleObject(handle, 5000) != 0: raise ValueError('O processo ainda está encerrando.')
    finally: k.CloseHandle(handle)


if __name__ == '__main__':
    import json
    base = Path(__file__).resolve().parent.parent
    config = base / 'caminho-gta.txt'
    game = config.read_text(encoding='utf-8-sig').strip() if config.is_file() else ''
    active = sessions(base, game)
    if sys.argv[1:] == ['--listar-json']:
        print(json.dumps(active, ensure_ascii=True)); sys.exit(0)
    if len(sys.argv) == 3 and sys.argv[1] == '--encerrar-confirmado' and sys.argv[2].isdigit():
        try: close_residual(int(sys.argv[2]), base, game)
        except (OSError, ValueError) as error: sys.exit(str(error))
        sys.exit(0)
    if not active: sys.exit('Nenhum processo desta instalação encontrado.')
    for item in active: print(f"PID {item['pid']} | { {True:'janela visível', False:'sem janela visível', None:'janela não verificada'}[item['visible']] } | {item['path']}")
    if len(sys.argv) == 2 and sys.argv[1].isdigit():
        pid = int(sys.argv[1])
    elif len(sys.argv) == 1:
        residual = [item for item in active if item['visible'] is False]
        if len(residual) != 1: sys.exit('Feche a sessão normalmente. Para selecionar um PID específico, execute este script com o PID.')
        pid = residual[0]['pid']
    else: sys.exit('Informe um PID válido.')
    if input(f'Encerrar à força o processo residual {pid}? Digite SIM para confirmar: ').strip().upper() != 'SIM':
        sys.exit('Cancelado.')
    try: close_residual(pid, base, game); print('Processo encerrado.')
    except (OSError, ValueError) as error: sys.exit(str(error))
