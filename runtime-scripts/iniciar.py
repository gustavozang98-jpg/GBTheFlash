"""Inicialização direta dos perfis Series X/S, configuração e coleta automática."""
from pathlib import Path
from datetime import datetime
from datetime import timezone
import configparser
import ctypes
import json
import hashlib
import os
import re
import subprocess
import sys
import shutil
import time
import runpy

BASE = Path(__file__).resolve().parent.parent
BIN = BASE / 'bin'
EXE = BIN / 'gbtheflash-runtime.exe'
HASH = (BIN / 'runtime.sha256').read_text(encoding='ascii').strip()


def startup_options():
    config = configparser.ConfigParser()
    config.read(BASE / 'gbtheflash.ini', encoding='utf-8-sig')
    section = config['inicializacao'] if config.has_section('inicializacao') else {}
    defaults = {'heap_compacto': True, 'blocos_textura_16mb': True,
                'cache_mip_64mb': True, 'iluminacao_estavel': True,
                'liberar_sr_apos_rr': True, 'barreiras_experimentais': False,
                'menor_consumo': True, 'coleta_automatica': True, 'medir_tempos_gpu': True,
                'teste_sem_leitores': False,
                'medir_neural_gpu': False, 'medir_memoria_recursos': False,
                'medir_copias_realocacao': False, 'ultrawide_auto': False}
    for key, default in defaults.items():
        if key in section:
            defaults[key] = section.getboolean(key)
    return defaults


def runtime_running():
    sessions = runpy.run_path(str(BIN / 'sessao_processos.py'))['sessions']
    return bool(sessions(BASE, TITLE))


def read_saved_title(base):
    """Le o caminho salvo pelo Selecionar-Executavel-GTA6.bat (caminho-gta.txt)."""
    cfg = base / 'caminho-gta.txt'
    if not cfg.is_file():
        return None
    try:
        for raw in cfg.read_text(encoding='utf-8-sig').splitlines():
            line = raw.strip().strip('"').strip("'").strip()
            if not line or line.startswith(('#', ';')):
                continue
            p = Path(os.path.expandvars(line)).expanduser()
            if p.is_dir():
                p = p / 'game_scarlett_master.exe'
            return p
    except OSError:
        return None
    return None


def find_title(base):
    """Localiza game_scarlett_master.exe via caminho-gta.txt ou busca automatica."""
    saved = read_saved_title(base)
    if saved is not None and saved.is_file():
        return saved
    direct = base / 'game_scarlett_master.exe'
    if direct.is_file():
        return direct
    for root in (base.parent, *base.parents[1:3]):
        candidate = root / 'GTA6.Xbox.v1.0.2.1-CYBERLEEK' / 'game_scarlett_master.exe'
        if candidate.is_file():
            return candidate
    for root in (base.parent, *base.parents[1:3]):
        candidate = root / 'game_scarlett_master.exe'
        if candidate.is_file():
            return candidate
    try:
        for child in base.parent.iterdir():
            try:
                if child == base or child.is_symlink() or not child.is_dir():
                    continue
                candidate = child / 'game_scarlett_master.exe'
                if candidate.is_file():
                    return candidate
            except OSError:
                continue
    except OSError:
        pass
    if saved is not None:
        return saved
    return base.parent / 'GTA6.Xbox.v1.0.2.1-CYBERLEEK' / 'game_scarlett_master.exe'


TITLE = find_title(BASE)


def file_digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def costly_history(base, families=None):
    """Le stalls de PSO grafico (>=150 ms) das sessoes recentes para preload prioritario."""
    costs = {}
    logs = base / 'logs'
    try:
        recent = sorted(
            (p for p in logs.glob('20*') if p.is_dir() and not p.is_symlink()
             and not bool(getattr(p.lstat(), 'st_file_attributes', 0) & 0x400)),
            reverse=True,
        )[:7]
    except OSError:
        recent = []
    for folder in [logs, *recent]:
        path = folder / 'play.log.err'
        try:
            if path.is_symlink() or not path.is_file():
                continue
            with path.open('rb') as f:
                for raw in iter(lambda: f.readline(65536), b''):
                    is_gbtheflash = b'pipeline: stall on draw/dispatch' in raw
                    is_gb_wait = b'waited for its pipeline in play' in raw
                    is_gb_delay = b'GB foreground pipeline delayed' in raw
                    if not (is_gbtheflash or is_gb_wait or is_gb_delay):
                        continue
                    row = re.sub(rb'\x1b\[[0-9;]*m', b'', raw)
                    if is_gbtheflash:
                        if b'kind="compute"' in row or b'kind=compute' in row:
                            continue
                        ms_m = re.search(rb'\bms=(\d{1,9})\b', row)
                        key_m = re.search(rb'\bkey=([a-f0-9]{32})\b', row)
                        if ms_m and key_m and int(ms_m[1]) >= 150:
                            ms = int(ms_m[1])
                            key = key_m[1].decode('ascii')
                            costs[key] = max(costs.get(key, 0), ms)
                            if families is not None:
                                px = re.search(rb'pixel\s+([a-f0-9]{16})', row)
                                if px:
                                    sh = px[1].decode('ascii')
                                    families[sh] = max(families.get(sh, 0), ms)
                        continue
                    if not re.search(rb'\bcompute=false\b', row):
                        continue
                    if is_gb_delay:
                        pending = re.search(rb'\bpso=([a-f0-9]{32})\b.*?\belapsed_ms=(\d{1,9})\b', row)
                        if pending and int(pending[2]) >= 250:
                            key = pending[1].decode('ascii')
                            costs[key] = max(costs.get(key, 0), int(pending[2]))
                        continue
                    m = re.search(rb'\bms=(\d{1,9})\b.*?\bpso=([a-f0-9]{32})\b', row)
                    if m and int(m[1]) >= 250:
                        ms = int(m[1])
                        key = m[2].decode('ascii')
                        costs[key] = max(costs.get(key, 0), ms)
                        if families is not None and b'quad=false' in row:
                            px = re.search(rb'\bpixel ([a-f0-9]{16})\b', row)
                            if px:
                                sh = px[1].decode('ascii')
                                families[sh] = max(families.get(sh, 0), ms)
        except OSError:
            continue
    return sorted(costs, key=costs.get, reverse=True)[:32]


def read_stream_budget(base):
    opt_file = base / 'options.ini'
    if not opt_file.is_file():
        return 'default'
    for line in opt_file.read_text(encoding='utf-8-sig').splitlines():
        item = re.fullmatch(r'stream_budget\s*=\s*(\d+|default)', line.strip())
        if item:
            return item[1]
    return 'default'


def ultrawide_display():
    """Detecta a proporção física do monitor principal como o runtime."""
    try:
        import ctypes
        user32 = ctypes.WinDLL('user32', use_last_error=True, winmode=0x800)
        metrics = user32.GetSystemMetrics
        metrics.argtypes = [ctypes.c_int]
        metrics.restype = ctypes.c_int
        dpi = user32.SetThreadDpiAwarenessContext
        dpi.argtypes = [ctypes.c_void_p]
        dpi.restype = ctypes.c_void_p
        previous = dpi(ctypes.c_void_p(-4))
        try:
            width, height = metrics(0), metrics(1)
        finally:
            if previous:
                dpi(previous)
        return width > 0 and height > 0 and width * 9 > height * 16
    except (AttributeError, OSError):
        return False


def resolution_params(settings, ultrawide_auto):
    """Preserva a escolha F10 ou deixa o runtime usar o tamanho nativo no Auto."""
    resolution = settings.get('picture', 'resolution', fallback='default').strip().lower()
    if re.fullmatch(r'\d{3,5}x\d{3,5}', resolution):
        # O preset explícito do F10 precede qualquer configuração ultrawide.
        return {'RESOLUTION': resolution}
    if ultrawide_auto and resolution in ('', 'auto', 'default') and ultrawide_display():
        # O automático só altera a saída em monitores mais largos que 16:9.
        # Em 16:9 o jogo conserva sua resolução salva, inclusive 4K no Series X.
        return {'ULTRAWIDE': 1}
    return {}


def prepare(console, safe=False, direct_queue=False, no_mods=False):
    if not (BIN / 'sessao_job.py').is_file():
        raise ValueError('O controle de encerramento da sessão está ausente. Reinstale o GBTheFlash.')
    if console not in ('series-s', 'series-x'):
        raise ValueError('Modelo invalido (use series-s ou series-x).')
    if not EXE.is_file():
        raise ValueError(f'Executavel do emulador ausente: {EXE}')
    if not TITLE.is_file():
        raise ValueError(
            f'Executavel do GTA VI nao encontrado em:\n  {TITLE}\n'
            'Abra GBTheFlash.exe e selecione a pasta do GTA.'
        )
    if file_digest(EXE) != HASH:
        raise ValueError('O runtime gbtheflash-runtime.exe não corresponde ao SHA-256 do pacote. Reinstale a versão correspondente do GBTheFlash.')

    stream_budget = read_stream_budget(BASE)
    cache_dir = (BASE / 'cache-safe') if safe else (BASE / 'cache')
    cache_dir.mkdir(parents=True, exist_ok=True)

    families = {}
    options = startup_options()
    # O histórico só orienta a prioridade de pré-compilação. No teste sem
    # leitores, evite percorrer os logs antigos durante a inicialização.
    costly = [] if options['teste_sem_leitores'] else costly_history(BASE, families)
    hot_pixels = sorted(families, key=families.get, reverse=True)[:8]

    settings = configparser.ConfigParser(interpolation=None)
    settings.read(BASE / 'data/7952987A/settings.ini', encoding='utf-8-sig')
    params = dict(
        NO_MODS=1 if safe or no_mods else 0,
        CACHE_DIR=cache_dir,
        DATA_DIR=BASE / 'data',
        DLSS_PATH=BIN / 'dlss',
        FSR_PATH=BIN / 'fsr',
        MNK_BINDINGS=BASE / 'bindings.ini',
        CARD_TIMES=1 if options['medir_tempos_gpu'] and not options['teste_sem_leitores'] else 0,
        # O perfil detalhado de cada passe pode inserir barreiras e leituras
        # na fila. Colete esses dados somente enquanto o F9 completo estiver aberto.
        CARD_TIMES_AUTO=1,
        NEURAL_GPU_TIMING=1 if options['medir_neural_gpu'] and not options['teste_sem_leitores'] else 0,
        RESOURCE_TRACE=1 if options['medir_memoria_recursos'] and not options['teste_sem_leitores'] else 0,
        MEM_LOG=1 if options['medir_memoria_recursos'] and not options['teste_sem_leitores'] else 0,
        D3D12MA_HEAP_TIMES=1 if options['medir_memoria_recursos'] and not options['teste_sem_leitores'] else 0,
        MIP_RELOCATION_GPU_TIMING=1 if options['medir_copias_realocacao'] and not options['teste_sem_leitores'] else 0,
        PERF_OVERLAY='0' if options['teste_sem_leitores'] else 'off',
        LOG='off' if options['teste_sem_leitores'] else 'info',
        # O relatorio detalhado de atrasos faz leituras atomicas e escreve avisos
        # durante a partida. Ative-o apenas em uma sessao de diagnostico.
        HITCH_MS='0' if options['teste_sem_leitores'] else os.environ.get('GBTHEFLASH_HITCH_MS', '0'),
        STALL_S=0,
        # Retenção opcional de mips para reutilização.
        KEPT_MIPS_MB=64 if options['cache_mip_64mb'] else 128,
        # Compilacao seletiva/rapida de PSOs + melhorias completas de CPU/GPU/frametime
        LAZY_PIPELINES=1,
        LAZY_DRAWN_REPLAY=1,
        CUT_PSO_PRELOAD=1,
        WARM_SIBLINGS=1,
        SUBMIT_AHEAD=0 if direct_queue else 1,
        TEXTURE_AT_CACHE=1,
        RECORD_PRIORITY=1,
        OPT_VIEW_MIRROR=1,
        OPT_RELEASE_HELD=1,
        REFLEX_SLEEP=0,
        SWAP_BUFFERS=2 if options['menor_consumo'] else 3,
        RESIDENCY_PRIORITY=1,
        SUBRENDER_FAST_POP=1,
        SUBRENDER_A2_FIRST=1,
        ASYNC_COMPUTE=1,
        GPU_DETILE=1,
        BARRIER_MERGE=1,
        STRIPED_SWEEP=1,
        UPLOAD_TAILS=1,
        MIPS_READ_POOL=1,
        DRIVER_CACHE_TRIM=1,
        COPY_SLAB=1,
        KEEP_DRAWN_PIPELINES=1,
        KEEP_WORLD_LOAD=1,
        COMPACT_TEXTURES='worker',
    )
    if options['heap_compacto']:
        params['CARD_HEAP_MB'] = 32
    if options['blocos_textura_16mb']:
        params['TEX_BLOCK_MB'] = 16
    if options['liberar_sr_apos_rr']:
        params['DLSS_KEEP_SR'] = 0
    if not options['menor_consumo']:
        params['INFLATE_CACHE_MB'] = 1024
    params['LIGHTING_3WAY_SYNC'] = 'past46'
    params['LIGHTING_SPLIT_4WAY'] = 0 if options['iluminacao_estavel'] else 1
    params['P11_SPLIT'] = 0 if options['iluminacao_estavel'] else 1
    params.update(resolution_params(settings, options['ultrawide_auto'] and not safe))
    if costly:
        params['GB_COSTLY'] = ','.join(costly)
    if hot_pixels:
        params['GB_HOT_PIXELS'] = ','.join(hot_pixels)
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.upper().startswith(('GBTHEFLASH_',))
    }
    env.update({'GBTHEFLASH_' + k: str(v) for k, v in params.items()})
    idle_trim = settings.get('picture', 'idle_heap_trim', fallback='off').strip().lower()
    neural_priority = settings.get('picture', 'neural_priority', fallback='on').strip().lower()
    env['GBTHEFLASH_EXPERIMENTAL_IDLE_HEAP_TRIM'] = '1' if not safe and idle_trim == 'on' else '0'
    env['GBTHEFLASH_NEURAL_PRIORITY'] = '1' if not safe and neural_priority in ('on', 'default') else '0'
    env['GBTHEFLASH_PS5_PRO_PROFILE'] = '1' if settings.get('picture', 'ps5_pro_profile', fallback='off').strip().lower() == 'on' else '0'
    env['GBTHEFLASH_SCOPED_BARRIERS'] = '1' if options['barreiras_experimentais'] else '0'
    env['GBTHEFLASH_BATCH_DETILE'] = '1'

    budget_config = configparser.ConfigParser(interpolation=None)
    budget_config.read(BASE / 'gbtheflash.ini', encoding='utf-8-sig')
    large_pages = budget_config.get('inicializacao', 'paginas_grandes', fallback='auto').strip().lower()
    if large_pages not in ('auto', 'on', 'off'):
        raise ValueError('paginas_grandes deve ser auto, on ou off.')
    large_pages_mb = budget_config.getint('inicializacao', 'paginas_grandes_mb', fallback=256)
    if not 0 <= large_pages_mb <= 4096:
        raise ValueError('paginas_grandes_mb deve estar entre 0 e 4096.')
    env['GBTHEFLASH_GUEST_LARGE_PAGES'] = '0' if safe or large_pages == 'off' else 'auto'
    env['GBTHEFLASH_GUEST_LARGE_PAGES_MB'] = str(large_pages_mb)
    env['GBTHEFLASH_COPY_SLAB_REUSE'] = '1' if not safe and budget_config.getboolean('inicializacao', 'reutilizar_slots_copia', fallback=True) else '0'
    # Search only during alias layout creation. Every candidate obeys the
    # existing overlap and format restrictions and the smallest is retained.
    env['GBTHEFLASH_ALIAS_PACK_BEST'] = '1' if not safe and budget_config.getboolean('inicializacao', 'empacotar_alias_melhor', fallback=True) else '0'
    alias_share = budget_config.get('inicializacao', 'compartilhar_alias', fallback='auto').strip().lower()
    if alias_share not in ('auto', 'on', 'off'):
        raise ValueError('compartilhar_alias deve ser auto, on ou off.')
    if not safe and alias_share != 'auto':
        env['GBTHEFLASH_ALIAS_SHARE'] = '1' if alias_share == 'on' else '0'
    geometry_mb = budget_config.getint('inicializacao', 'geometria_bloco_mb', fallback=4)
    if geometry_mb not in (1, 2, 4):
        raise ValueError('geometria_bloco_mb deve ser 1, 2 ou 4.')
    env['GBTHEFLASH_GEOMETRY_CHUNK_MB'] = str(4 if safe else geometry_mb)
    env['GBTHEFLASH_SHARPEN_RCAS_TILE'] = '1' if not safe and budget_config.getboolean('inicializacao', 'rcas_hdr_em_blocos', fallback=True) else '0'
    mfg = runpy.run_path(str(BIN / 'gerenciar_mfg.py'))
    mode = settings.get('picture', 'mfg_unlocker', fallback='default').strip().lower()
    if mode == 'default':
        mode = budget_config.get('inicializacao', 'mfg_unlocker', fallback='auto').strip().lower()
    if mode not in ('auto', 'on', 'off'):
        raise ValueError('MFG deve ser automático, ligado ou desligado.')
    if mfg['requested'](mode, settings.get('picture', 'frame_generator', fallback='default'),
                        settings.get('picture', 'frame_generation', fallback='off'), safe):
        dll = mfg['verified_path']()
        if dll is None:
            raise ValueError('MFG ausente ou inválido. Reinstale o pacote ou desligue MFG.')
        env['GBTHEFLASH_MFG_UNLOCKER'] = str(dll)
    card_budget = budget_config.getint('inicializacao', 'orcamento_vram_mb', fallback=0)
    if not 0 <= card_budget <= 65536:
        raise ValueError('orcamento_vram_mb deve estar entre 0 e 65536.')
    args = [str(EXE), 'run', str(TITLE), '--console', console, '--execute']
    if card_budget:
        args.extend(['--card-budget', str(card_budget)])
    if stream_budget != 'default':
        args.extend(['--stream-budget', stream_budget])
    args.extend(['--', '-skipToIIS'])
    return args, env


def finalize_session(base, started_ns, exit_code):
    """Salva evidências da sessão encerrada e executa a auditoria local."""
    logs = base / 'logs'
    try:
        manifest_path = logs / 'session.json'
        manifest = json.loads(manifest_path.read_text(encoding='utf-8-sig'))
        manifest['endedUtc'] = datetime.now(timezone.utc).isoformat()
        manifest['exitCode'] = exit_code
        manifest_path.write_text(json.dumps(manifest, indent=2), encoding='utf-8')
        validator = base / 'Auditoria/validar_sessao.py'
        if not startup_options()['teste_sem_leitores'] and validator.is_file():
            result = subprocess.run(
                [sys.executable, '-B', '-X', 'utf8', str(validator), '--pasta', str(logs),
                 '--saida', str(logs / 'validacao-atual.json')],
                cwd=base, capture_output=True, text=True, timeout=30)
            if result.returncode:
                print(f'Falha na auditoria da sessao: {result.stderr.strip()}', file=sys.stderr)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        # A coleta nao deve impedir a saida do jogo ou a proxima abertura.
        print(f'Falha ao finalizar os registros da sessao: {error}', file=sys.stderr)


def main():
    import runpy
    console = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith('--') else 'series-s'
    flags = sys.argv[2:] if len(sys.argv) > 1 and not sys.argv[1].startswith('--') else sys.argv[1:]
    allowed = {'--verificar', '--seguro', '--fila-direta', '--sem-mods'}
    if len(flags) != len(set(flags)) or not set(flags).issubset(allowed):
        raise ValueError('Opcao invalida (permitido: --verificar, --seguro, --fila-direta, --sem-mods).')
    safe = '--seguro' in flags
    no_mods = safe or '--sem-mods' in flags
    if '--verificar' not in flags and runtime_running():
        raise ValueError('Já existe uma sessão desta instalação. Feche-a antes de iniciar outra.')
    if '--verificar' not in flags:
        # Uma revisão preparada só pode substituir o runtime depois que a
        # sessão anterior terminar. --verificar não aplica atualizações.
        runpy.run_path(str(BIN / 'perfil_f10.py'))['apply'](BASE / 'data/7952987A/settings.ini')
        runpy.run_path(str(BIN / 'gerenciar_mods.py'))['apply'](no_mods=no_mods, recovery=safe)
    args, env = prepare(console, safe=safe, direct_queue='--fila-direta' in flags, no_mods=no_mods)
    saves = runpy.run_path(str(BIN / 'perfis_saves.py'))
    save_profile = saves['selected']()
    env.pop('PORTGB_SAVE_PROFILE', None)
    if save_profile != 'original':
        if not saves['runtime_supported'](staged=False):
            raise ValueError('O runtime ativo não suporta a jogada selecionada. A jogada original foi preservada.')
        env['PORTGB_SAVE_PROFILE'] = save_profile
    mode = 'Recuperação' if safe else 'Normal (F10 livre)'
    sl = ' | Streamline' if (BIN / 'streamline' / 'sl.interposer.dll').is_file() else ''
    print(
        f'GBTheFlash | {EXE.name} | Series {console[-1].upper()} | {mode}'
        f' | SHA-256 {HASH} | barreiras {env["GBTHEFLASH_SCOPED_BARRIERS"]}{sl}',
        flush=True,
    )
    if '--verificar' in flags:
        print(f'Jogo: {TITLE}')
        print('Caminhos, bindings.ini e SHA-256 conferidos. Nenhum programa iniciado.')
        return 0
    if runtime_running():
        raise ValueError('Já existe uma sessão desta instalação. Feche-a antes de iniciar outra.')
    logs = BASE / 'logs'
    logs.mkdir(exist_ok=True)
    folder = logs / datetime.now().strftime('%Y%m%d-%H%M%S-%f')
    for name in ('play.log', 'play.log.err', 'session.json', 'validacao-atual.json'):
        p = logs / name
        if p.exists():
            if p.is_symlink() or not p.is_file():
                raise ValueError('Caminho de log inesperado.')
            folder.mkdir(exist_ok=True)
            p.rename(folder / name)
    manifest = {'startedUtc': datetime.now(timezone.utc).isoformat(), 'runtime': EXE.name,
                'saveProfile': save_profile,
                'sha256': HASH, 'console': console, 'safe': safe, 'command': args[1:],
                'environment': {k: v for k, v in env.items() if k.startswith(('GBTHEFLASH_', 'PORTGB_SAVE_'))},
                'configs': {p: (BASE / p).read_text(encoding='utf-8-sig') for p in
                            ('options.ini', 'gbtheflash.ini', 'bindings.ini', 'data/7952987A/settings.ini')
                            if (BASE / p).is_file()}}
    (logs / 'session.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    started_ns = time.time_ns()
    SessionJob = runpy.run_path(str(BIN / 'sessao_job.py'))['SessionJob']
    with SessionJob(BASE) as job:
        with (logs / 'play.log').open('xb') as out, (logs / 'play.log.err').open('xb') as err:
            with subprocess.Popen(args, env=env, cwd=BASE, stdout=out, stderr=err) as game:
                collector_process = None
                try:
                    try:
                        job.attach(game)
                    except OSError:
                        game.kill()
                        game.wait()
                        raise
                    collector = BIN / 'coletar.py'
                    options = startup_options()
                    if options['coleta_automatica'] and not options['teste_sem_leitores'] and collector.is_file():
                        pythonw = Path(sys.executable).with_name('pythonw.exe')
                        try:
                            collector_process = subprocess.Popen([str(pythonw if pythonw.is_file() else Path(sys.executable)),
                                              '-I', '-B', '-X', 'utf8', str(collector), '--pid', str(game.pid)],
                                             cwd=BASE, creationflags=subprocess.CREATE_NO_WINDOW,
                                             stdout=subprocess.DEVNULL, stderr=err)
                        except OSError as error:
                            print(f'Falha ao iniciar coleta: {error}', file=sys.stderr)
                    exit_code = job.wait(game)
                finally:
                    job.stop()
                    if collector_process is not None and collector_process.poll() is None:
                        collector_process.terminate()
                        try:
                            collector_process.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            collector_process.kill()
                            collector_process.wait()
    finalize_session(BASE, started_ns, exit_code)
    return exit_code


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, configparser.Error, subprocess.CalledProcessError) as e:
        sys.exit(str(e))
