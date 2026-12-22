"""Vincula os processos desta sessão a um Job Object do Windows."""
import ctypes
from ctypes import wintypes as w
import os
from pathlib import Path
import subprocess
import sys

SIZE_T = ctypes.c_size_t
SYNCHRONIZE = 0x00100000
QUERY_LIMITED = 0x1000
KILL_ON_CLOSE = 0x2000

class BasicLimits(ctypes.Structure):
    _fields_ = [('process_time', ctypes.c_longlong), ('job_time', ctypes.c_longlong),
                ('flags', w.DWORD), ('min_working_set', SIZE_T), ('max_working_set', SIZE_T),
                ('active_process_limit', w.DWORD), ('affinity', SIZE_T),
                ('priority', w.DWORD), ('scheduling', w.DWORD)]

class IoCounters(ctypes.Structure):
    _fields_ = [(name, ctypes.c_ulonglong) for name in
                ('read_ops', 'write_ops', 'other_ops', 'read_bytes', 'write_bytes', 'other_bytes')]

class ExtendedLimits(ctypes.Structure):
    _fields_ = [('basic', BasicLimits), ('io', IoCounters), ('process_memory', SIZE_T),
                ('job_memory', SIZE_T), ('peak_process_memory', SIZE_T), ('peak_job_memory', SIZE_T)]

def kernel():
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    k.CreateJobObjectW.argtypes = [ctypes.c_void_p, w.LPCWSTR]
    k.CreateJobObjectW.restype = w.HANDLE
    k.SetInformationJobObject.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.DWORD]
    k.AssignProcessToJobObject.argtypes = [w.HANDLE, w.HANDLE]
    k.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
    k.OpenProcess.restype = w.HANDLE
    k.QueryFullProcessImageNameW.argtypes = [w.HANDLE, w.DWORD, w.LPWSTR, ctypes.POINTER(w.DWORD)]
    k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
    k.WaitForSingleObject.restype = w.DWORD
    k.CloseHandle.argtypes = [w.HANDLE]
    return k

class SessionJob:
    def __init__(self, base):
        self.k = kernel()
        self.job = self.k.CreateJobObjectW(None, None)
        self.parent = None
        if not self.job:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            limits = ExtendedLimits()
            limits.basic.flags = KILL_ON_CLOSE
            if not self.k.SetInformationJobObject(self.job, 9, ctypes.byref(limits), ctypes.sizeof(limits)):
                raise ctypes.WinError(ctypes.get_last_error())
            # Só acompanhar o launcher desta instalação quando ele for o pai real.
            parent = self.k.OpenProcess(QUERY_LIMITED | SYNCHRONIZE, False, os.getppid())
            if parent:
                buf = ctypes.create_unicode_buffer(32768)
                size = w.DWORD(len(buf))
                expected = os.path.normcase(os.path.realpath(Path(base) / 'GBTheFlash.exe'))
                if self.k.QueryFullProcessImageNameW(parent, 0, buf, ctypes.byref(size)) and \
                   os.path.normcase(os.path.realpath(buf.value)) == expected:
                    self.parent = parent
                else:
                    self.k.CloseHandle(parent)
        except BaseException:
            self.close()
            raise

    def attach(self, process):
        if not self.k.AssignProcessToJobObject(self.job, int(process._handle)):
            raise ctypes.WinError(ctypes.get_last_error())

    def wait(self, process):
        while True:
            try:
                return process.wait(timeout=1)
            except subprocess.TimeoutExpired:
                if self.parent and self.k.WaitForSingleObject(self.parent, 0) == 0:
                    print('Launcher encerrado. Finalizando os processos desta sessão.', file=sys.stderr, flush=True)
                    self.stop()
                    process.wait(timeout=15)
                    return 1  # Sessão interrompida pelo fechamento do launcher.

    def stop(self):
        if self.job:
            self.k.CloseHandle(self.job)
            self.job = None

    def close(self):
        self.stop()
        if self.parent:
            self.k.CloseHandle(self.parent)
            self.parent = None

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
