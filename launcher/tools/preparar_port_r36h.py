#!/usr/bin/env python3
"""Prepara, em uma pasta nova do PC, um port de teste para o R36H."""
import argparse
from pathlib import Path
import shutil

WRAPPER = r'''#!/bin/sh
# Entrada de teste do Felivium: lançada pelo menu Ports, não pelo boot.
set -eu
case "$(uname -m)" in
    aarch64|arm64) ;;
    *) printf '%s\n' "Felivium R36H requer Linux ARM64." >&2; exit 1 ;;
esac
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$here/felivium"
# Não forçar driver, permissões, clocks nem o perfil do RetroArch.
# As capacidades gráficas e os controles são verificados no aparelho.
export FELIVIUM_RUNTIME=r36h
exec ./felivium-launcher
'''

def is_aarch64(path):
    with path.open("rb") as data:
        h = data.read(20)
    return (len(h) == 20 and h[:6] == b"\x7fELF\x02\x01"
            and int.from_bytes(h[18:20], "little") == 183)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binario", type=Path, required=True)
    parser.add_argument("--saida", type=Path, required=True)
    args = parser.parse_args()
    if args.binario.is_symlink() or not args.binario.is_file() or not is_aarch64(args.binario):
        parser.error("forneça o binário Felivium Linux AArch64; não use o executável x86-64")
    if args.saida.exists() or args.saida.is_symlink():
        parser.error("use uma pasta de saída nova; não será sobrescrita")
    args.saida.mkdir()
    target = args.saida / "ports"
    content = target / "felivium"
    content.mkdir(parents=True)
    entry = target / "Felivium - teste.sh"
    entry.write_text(WRAPPER)
    entry.chmod(0o755)
    launcher = content / "felivium-launcher"
    shutil.copyfile(args.binario, launcher)
    launcher.chmod(0o755)
    (args.saida / "LEIA-ANTES.txt").write_text(
        "Pacote de teste sem ROMs, saves ou scripts de instalação.\n"
        "A arquitetura do binário foi conferida; compatibilidade de SDL e glibc ainda precisa de teste.\n"
        "Copie as entradas de ports só depois que a cópia de trabalho do firmware tiver dado boot.\n"
        "Sem catálogo local, o teste abre as demonstrações integradas ao Felivium.\n"
        "Não modifica inicialização, RetroArch, partições nem cartão original.\n"
    )
    print(f"Pacote preparado em {args.saida}")

if __name__ == "__main__":
    main()
