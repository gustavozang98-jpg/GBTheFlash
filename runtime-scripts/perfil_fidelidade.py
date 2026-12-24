"""Alterna o perfil PS5 Pro com as mesmas regras do F10, com o jogo fechado."""
import configparser
from pathlib import Path
import runpy
import sys

root = Path(__file__).resolve().parents[1]
settings = root / "data/7952987A/settings.ini"
backup = root / "data/7952987A/settings.antes-fidelidade.ini"


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in ("aplicar", "restaurar"):
        sys.exit("Uso: python bin/perfil_fidelidade.py aplicar|restaurar")
    profile = runpy.run_path(str(Path(__file__).with_name("perfil_f10.py")))
    if sys.argv[1] == "restaurar":
        if not backup.exists():
            sys.exit("Backup ausente.")
        # Restaura a chave do perfil. As escolhas feitas depois continuam válidas.
        parser = configparser.ConfigParser(interpolation=None)
        parser.read(backup, encoding="utf-8-sig")
        previous = parser.get("picture", "ps5_pro_profile", fallback=None)
        profile["set_picture_value"](settings, "ps5_pro_profile", previous)
        profile["apply"](settings)
        print("Perfil anterior restaurado. O backup foi preservado.")
        return
    if backup.exists():
        sys.exit("Backup já existe. Preserve-o ou mova-o antes de aplicar novamente.")
    backup.write_bytes(settings.read_bytes())
    profile["set_picture_value"](settings, "ps5_pro_profile", "on")
    profile["apply"](settings)
    print("Perfil aplicado. Reinicie o jogo para aplicar.")


if __name__ == "__main__":
    main()
