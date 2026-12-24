"""Compartilha opções dos mods PortGB com o F10 e o launcher."""
from pathlib import Path
import configparser
import runpy

ROOT = Path(__file__).resolve().parent.parent
INI = ROOT / 'data/7952987A/settings.ini'
MODS = ('prone', 'cidade-viva', 'menu', 'living-traffic')


def key(mod, field):
    return 'portgb_mod_' + mod.replace('-', '_') + '_' + field


def read():
    p = configparser.ConfigParser(interpolation=None, strict=False)
    if INI.is_file():
        p.read(INI, encoding='utf-8-sig')
    return p['picture'] if p.has_section('picture') else {}


def decode(text, kind):
    if text is None or text.lower() == 'default':
        return None
    if kind == 'bool':
        return {'on': True, 'off': False, 'true': True, 'false': False,
                '1': True, '0': False}.get(text.lower())
    try:
        n = float(text)
        return int(n) if n.is_integer() else n
    except (ValueError, OverflowError):
        return None


def encode(value):
    return ('on' if value else 'off') if type(value) is bool else str(value)


def write(values, only_missing=False):
    """Altera apenas chaves do PortGB, preservando as outras linhas do arquivo."""
    if not INI.is_file():
        INI.parent.mkdir(parents=True, exist_ok=True)
        INI.write_text('[picture]\n', encoding='utf-8')
    helper = runpy.run_path(str(ROOT / 'bin/perfil_f10.py'))
    raw, text, parser, section = helper['_read'](INI)
    old = parser['picture']
    updates = {k: encode(v) for k, v in values.items() if not only_missing or k not in old}
    helper['_save_text'](INI, raw, text, helper['_edit'](text, section, updates))


def active(choices):
    ini = read()
    result = dict(choices)
    for mod in MODS:
        value = decode(ini.get(key(mod, 'active')), 'bool')
        if mod in result and value is not None:
            result[mod] = value
    return result


def prepare(choices, values):
    data = {key(mod, 'active'): choices.get(mod, False) for mod in MODS}
    if 'weather' in choices:
        data['random_weather'] = choices['weather']
    for mod, fields in values.items():
        data.update({key(mod, field): value for field, value in fields.items()})
    write(data, only_missing=True)


def update_choices(choices):
    data = {key(mod, 'active'): choices[mod] for mod in MODS if mod in choices}
    if 'weather' in choices:
        data['random_weather'] = choices['weather']
    write(data)


def update_fields(mod, values):
    write({key(mod, field): value for field, value in values.items()})
