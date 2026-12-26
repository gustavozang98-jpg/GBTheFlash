"""Valida a preparação do motor sem abrir o jogo ou carregar bibliotecas."""
from pathlib import Path
import os
import runpy
import shutil
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


def check(package):
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        (base / 'bin').mkdir()
        (base / 'data/7952987A').mkdir(parents=True)
        for name in ('gbtheflash.ini', 'options.ini', 'bin/mfg/MFGUnlocker.dll',
                     'bin/runtime.sha256', 'bin/gerenciar_mfg.py', 'bin/sessao_job.py',
                     'bin/iniciar.py', 'bin/gbtheflash-runtime.exe'):
            dest = base / name
            dest.parent.mkdir(exist_ok=True)
            shutil.copy2(package / name, dest)
        prepare = runpy.run_path(str(base / 'bin/iniciar.py'))['prepare']
        prepare.__globals__['TITLE'] = base / 'options.ini'
        dll = base / 'bin/mfg/MFGUnlocker.dll'
        key = 'GBTHEFLASH_MFG_UNLOCKER'
        with patch.dict(os.environ, {key: 'ignored.dll'}):
            for mode, generator, count, safe, wanted in [
                ('off','dlss','4x',False,False), ('auto','dlss','2x',False,False),
                ('auto','dlss','3x',False,True), ('auto','dlss','6x',False,True),
                ('auto','fsr','3x',False,False), ('auto','xess','4x',False,False),
                ('on','dlss','4x',True,False), ('on','dlss','2x',False,True)]:
                (base / 'data/7952987A/settings.ini').write_text(
                    f'[picture]\nmfg_unlocker={mode}\nframe_generator={generator}\nframe_generation={count}\n')
                for console in ('series-x','series-s'):
                    _, env = prepare(console, safe=safe, no_mods=console == 'series-s')
                    assert env.get(key) == (str(dll) if wanted else None), (mode, generator, count, safe)
                    assert env['GBTHEFLASH_NO_MODS'] == str(int(safe or console == 'series-s'))
            dll.write_bytes(b'invalid')
            try:
                prepare('series-x')
            except ValueError as exc:
                assert 'MFG' in str(exc)
            else:
                raise AssertionError('DLL inválida aceita')
    print('OK: 16 cenários de inicialização e rejeição de DLL inválida')


if __name__ == '__main__':
    import sys
    check(Path(sys.argv[1]).resolve())
