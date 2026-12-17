#!/usr/bin/env python3
"""Inspeciona uma cópia da configuração do Quick Mode sem executar nada dela."""
import argparse
from pathlib import Path
import re

PATTERN = re.compile(r"(?m)^\s*(?:ExecStart\s*=[^\n]*|Environment\s*=[^\n]*)(?:lastgame\.sh|quickmode\.sh)")
SCRIPT = "usr/local/bin/quickmode.sh"
UNIT = "etc/systemd/system/firstboot.service"
DROPINS = "etc/systemd/system/firstboot.service.d"
LAST = "home/ark/.config/lastgame.sh"


def plain(root, suffix):
    base = Path(root)
    if base.is_symlink() or not base.is_dir():
        return None
    for name in Path(suffix).parts:
        base /= name
        if base.is_symlink():
            return None
    return base


def inspect(root):
    unit = plain(root, UNIT)
    if not unit or not unit.is_file():
        return "nao-verificado"
    drop = plain(root, DROPINS)
    if drop is None or (drop.exists() and not drop.is_dir()):
        return "nao-verificado"
    files = [unit]
    if drop.is_dir():
        files.extend(sorted(drop.glob("*.conf")))
    if len(files) > 32:
        return "nao-verificado"
    result = "sem-gancho-detectado"
    for f in files:
        if f.is_symlink() or not f.is_file() or f.stat().st_size > 16 * 1024:
            return "nao-verificado"
        if PATTERN.search(f.read_text(encoding="utf-8",errors="replace")):
            return "gancho-ativo"
    for p in (SCRIPT, LAST):
        f = plain(root,p)
        if f is None:
            return "nao-verificado"
        if f.is_file():
            result = "artefatos-legados"
    return result


if __name__ == "__main__":
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--copia-do-sistema",type=Path,required=True)
    root=ap.parse_args().copia_do_sistema
    if root.resolve()==Path("/"):
        ap.error("use cópia offline; a raiz ativa não é inspecionada")
    print(inspect(root))
