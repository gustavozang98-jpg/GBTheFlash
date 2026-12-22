"""Teste Windows com processos auxiliares criados exclusivamente pelo teste."""
import ctypes
from pathlib import Path
import runpy
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SessionJob = runpy.run_path(str(ROOT / 'runtime-scripts/sessao_job.py'))['SessionJob']
CHILD = """
import subprocess,sys,time
time.sleep(1)
p=subprocess.Popen([sys.executable,'-I','-c','import time; time.sleep(60)'])
print(p.pid,flush=True)
time.sleep(float(sys.argv[1]))
"""

def test(natural):
    with SessionJob(ROOT) as job:
        with subprocess.Popen([sys.executable, '-I', '-c', CHILD, '0.2' if natural else '60'],
                              stdout=subprocess.PIPE, text=True,
                              creationflags=subprocess.CREATE_NO_WINDOW) as child:
            handle = None
            try:
                job.attach(child)
                pid = int(child.stdout.readline().strip())
                handle = job.k.OpenProcess(0x00100000, False, pid)
                if not handle:
                    raise ctypes.WinError(ctypes.get_last_error())
                if natural:
                    assert job.wait(child) == 0
                job.stop()
                child.wait(timeout=10)
                assert job.k.WaitForSingleObject(handle, 10000) == 0, 'Descendente permaneceu ativo'
            finally:
                job.stop()
                if child.poll() is None:
                    child.kill()
                    child.wait()
                if handle:
                    job.k.CloseHandle(handle)

def test_launcher_closed():
    with subprocess.Popen([sys.executable, '-I', '-c', 'import time; time.sleep(60)'],
                          creationflags=subprocess.CREATE_NO_WINDOW) as launcher:
        try:
            with SessionJob(ROOT) as job:
                # O handle representa o launcher criado por este teste.
                if job.parent:
                    job.k.CloseHandle(job.parent)
                job.parent = job.k.OpenProcess(0x00100000, False, launcher.pid)
                if not job.parent:
                    raise ctypes.WinError(ctypes.get_last_error())
                with subprocess.Popen([sys.executable, '-I', '-c', 'import time; time.sleep(60)'],
                                      creationflags=subprocess.CREATE_NO_WINDOW) as child:
                    try:
                        job.attach(child)
                        launcher.terminate()
                        launcher.wait(timeout=10)
                        assert job.wait(child) != 0
                    finally:
                        job.stop()
                        if child.poll() is None:
                            child.kill()
                            child.wait()
        finally:
            if launcher.poll() is None:
                launcher.kill()
                launcher.wait()

if __name__ == '__main__':
    test(False)
    test(True)
    test_launcher_closed()
    print('OK: encerramento da sessão, descendentes e fechamento do launcher.')
