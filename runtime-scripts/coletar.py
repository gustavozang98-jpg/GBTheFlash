"""Coleta local leve de CPU e memória do processo da sessão no Windows."""
import argparse
import ctypes
from ctypes import wintypes
from datetime import datetime, timezone
import json
from pathlib import Path
import time


class MemoryCounters(ctypes.Structure):
    _fields_ = [('cb', wintypes.DWORD), ('PageFaultCount', wintypes.DWORD)] + [
        (name, ctypes.c_size_t) for name in (
            'PeakWorkingSetSize', 'WorkingSetSize', 'QuotaPeakPagedPoolUsage',
            'QuotaPagedPoolUsage', 'QuotaPeakNonPagedPoolUsage', 'QuotaNonPagedPoolUsage',
            'PagefileUsage', 'PeakPagefileUsage', 'PrivateUsage')]


def collect(pid, directory, limit=0, interval=5):
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    psapi = ctypes.WinDLL('psapi', use_last_error=True)
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.WaitForSingleObject.restype = wintypes.DWORD
    kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(MemoryCounters), wintypes.DWORD]
    handle = kernel.OpenProcess(0x00100000 | 0x0400 | 0x0010, False, pid)
    if not handle:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        directory.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
        with (directory / f'coleta-{stamp}-{pid}.jsonl').open('x', encoding='utf-8') as out:
            previous = None
            count = 0
            while kernel.WaitForSingleObject(handle, 0) == 0x102:
                created, exited, system, user = (wintypes.FILETIME() for _ in range(4))
                mem = MemoryCounters()
                mem.cb = ctypes.sizeof(mem)
                if not kernel.GetProcessTimes(handle, ctypes.byref(created), ctypes.byref(exited),
                                              ctypes.byref(system), ctypes.byref(user)):
                    raise ctypes.WinError(ctypes.get_last_error())
                if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(mem), mem.cb):
                    raise ctypes.WinError(ctypes.get_last_error())
                cpu = sum((t.dwHighDateTime << 32) | t.dwLowDateTime for t in (system, user)) / 10_000_000
                now = time.monotonic()
                percent = None if previous is None else round(100 * (cpu - previous[1]) / (now - previous[0]), 2)
                previous = (now, cpu)
                out.write(json.dumps({'utc': datetime.now(timezone.utc).isoformat(), 'pid': pid,
                                      'cpu_percent_one_core': percent, 'working_set_bytes': mem.WorkingSetSize,
                                      'private_bytes': mem.PrivateUsage}) + '\n')
                out.flush()
                count += 1
                if limit and count >= limit:
                    break
                if kernel.WaitForSingleObject(handle, int(interval * 1000)) != 0x102:
                    break
    finally:
        kernel.CloseHandle(handle)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--pid', type=int, required=True)
    parser.add_argument('--amostras', type=int, default=0, help=argparse.SUPPRESS)
    parser.add_argument('--pasta', type=Path, default=Path(__file__).resolve().parent.parent / 'logs', help=argparse.SUPPRESS)
    parser.add_argument('--intervalo', type=float, default=5, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.pid <= 0 or args.amostras < 0 or args.intervalo < 0.1:
        parser.error('Parâmetros de coleta inválidos.')
    collect(args.pid, args.pasta, args.amostras, args.intervalo)
