"""Opções gerais de controle compartilhadas com o arquivo bindings.ini."""
from pathlib import Path
import re
import json

ROOT = Path(__file__).resolve().parent.parent
BINDINGS = ROOT / 'bindings.ini'
PROFILE = ROOT / 'bin/perfil-preferido.json'

# A ordem acompanha as opções gerais da aba Controles do F10.
FIELDS = (
    ('Sensitivity', 'Sensibilidade do direcional', 'Velocidade do direcional direito.',
     ('0.045', '0.075', '0.100', '0.135', '0.175', '0.220', '0.280', '0.350')),
    ('InvertY', 'Inverter eixo Y', 'Inverte a direção vertical da câmera.', ('0', '1')),
    ('SprintMode', 'Modo de corrida', 'Define como o atalho de corrida funciona.', ('tap', 'holda', 'click', 'hold')),
    ('KeyboardDriving', 'Direção pelo teclado', 'Permite dirigir pelo teclado.', ('0', '1')),
    ('VehicleAutoCenter', 'Centralização da câmera', 'Centralização da câmera do veículo.', ('off', 'auto', 'on')),
    ('AutoPadLayout', 'Layout automático', 'Adapta o layout ao controle.', ('0', '1')),
    ('Prompts', 'Ícones dos botões', 'Escolhe os ícones exibidos na tela. Requer nova sessão.',
     ('auto', 'keys', 'xbox', 'playstation')),
)


ALIASES = {
    'keyboard_driving': 'keyboarddriving',
    'vehicle_auto_center': 'vehicleautocenter',
    'auto_pad_layout': 'autopadlayout',
}


def parse(text):
    # O F10 ignora cabeçalhos de seção e usa a última ocorrência de cada opção.
    settings = {}
    for line in text.lstrip('\ufeff').splitlines():
        key, sep, value = line.partition('#')[0].partition('=')
        if not sep:
            continue
        key = key.strip().lower()
        key = ALIASES.get(key, key)
        value = value.strip().lower()
        if key in ('keyboarddriving', 'autopadlayout', 'inverty'):
            if value in ('true', 'yes', 'on'):
                value = '1'
            elif value in ('false', 'no', 'off'):
                value = '0'
        elif key == 'vehicleautocenter':
            if value in ('0', 'false', 'no', 'never'):
                value = 'off'
            elif value in ('1', 'true', 'yes', 'stock'):
                value = 'on'
            elif value in ('pc', 'delay'):
                value = 'auto'
        settings[key] = value
    return settings


def update_control(text, key, value, nl):
    validate(key, value)
    names = [key] + [alias for alias, name in ALIASES.items() if name == key.lower()]
    pattern = r'(?im)^([ \t]*(?:' + '|'.join(map(re.escape, names)) + r')[ \t]*=[ \t]*)[^#\r\n]*?([ \t]*(?:#[^\r\n]*)?)(?=\r?$)'
    result, count = re.subn(pattern, lambda m: m[1] + value + m[2], text)
    if count:
        return result
    return text + (nl if text and not text.endswith('\n') else '') + key + ' = ' + value + nl


def read():
    current = parse(BINDINGS.read_text(encoding='utf-8-sig')) if BINDINGS.is_file() else {}
    saved = {}
    if PROFILE.is_file():
        files = json.loads(PROFILE.read_text(encoding='utf-8'))['files']
        if files.get('bindings'):
            saved = parse(files['bindings'])
    result = []
    for key, label, about, choices in FIELDS:
        value = current.get(key.lower(), choices[0])
        preferred = saved.get(key.lower())
        result.append(dict(key=key, label=label, about=about, choices=list(choices),
                           value=value, preferred=preferred))
    return result


def validate(key, value):
    if not any(name == key and value in choices for name, _, _, choices in FIELDS):
        raise ValueError('Opção de controle inválida.')
