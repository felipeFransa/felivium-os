#!/usr/bin/python3
"""Tela independente e somente de leitura. Nenhuma partição é modificada."""
import argparse
import os
import sys
from pathlib import Path

FASES = {
    "aguardando": ("Aguardando o firmware",
                   "O sistema ainda vai iniciar o preparo do cartão.",
                   "Mantenha o console ligado. Pode haver mais de um reinício."),
    "preparando": ("Preparando o cartão",
                   "O firmware está preparando a área dos jogos.",
                   "Não remova o cartão. Aguarde o reinício automático."),
    "pronto": ("Cartão pronto para uso",
               "A área de jogos está montada em exFAT.",
               "Você já pode abrir o Felivium e importar sua biblioteca."),
    "erro": ("Não foi possível confirmar o preparo",
             "A área de jogos não está disponível como esperado.",
             "Não formate o cartão. Abra a recuperação para verificar o armazenamento."),
}

def escolher(firstboot, segunda_passagem, montado_exfat_rw, estrutura):
    # firstboot é removido tanto no sucesso quanto na falha pelo firmware.
    if firstboot:
        return "preparando" if segunda_passagem else "aguardando"
    return "pronto" if montado_exfat_rw and estrutura else "erro"

def raizes_exfat(mountinfo):
    """Reconhece uma montagem real /roms, não a pasta no sistema raiz."""
    for row in mountinfo.splitlines():
        prefix, separator, suffix = row.partition(" - ")
        if not separator:
            continue
        fields, fs = prefix.split(), suffix.split()
        if len(fields) < 6 or len(fs) < 3:
            continue
        if fields[4] == "/roms" and fs[0] == "exfat":
            return ("rw" in fields[5].split(",") and "rw" in fs[2].split(","))
    return False

def verificar():
    boot = Path("/boot")
    source = Path("/proc/self/mountinfo")
    try:
        mounted = raizes_exfat(source.read_text())
    except OSError:
        mounted = False
    # São diretórios esperados do acervo inicial, não prova de que todo arquivo foi extraído.
    estrutura = mounted and all(Path("/roms", p).is_dir() for p in ("gba", "ports"))
    return escolher((boot / "firstboot.sh").is_file(), (boot / "doneit").exists(), mounted, estrutura)

def tela(fase, tty, demo):
    titulo, descricao, instrucoes = FASES[fase]
    if tty:
        print("\x1b[2J\x1b[H", end="")
    print("FELIVIUM OS")
    print("Primeira inicialização")
    if demo:
        print("Prévia • sem alterações no cartão")
    print()
    print(titulo); print(descricao); print()
    print(instrucoes)
    if fase == "erro":
        print("Nenhuma ação foi executada nesta tela.")
    return sys.stdout.flush()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--demo", choices=FASES)
    modes.add_argument("--verificar", action="store_true")
    parser.add_argument("--aguardar-confirmacao", action="store_true",
                        help="mantém a tela até Enter quando houver uma TTY")
    args = parser.parse_args()
    fase = args.demo if args.demo else verificar()
    tela(fase, sys.stdout.isatty(), args.demo is not None)
    if args.aguardar_confirmacao and sys.stdin.isatty():
        try:
            input("\nPressione Enter para sair da tela. ")
        except EOFError:
            pass
    return {"aguardando": 10, "preparando": 11, "pronto": 0, "erro": 12}[fase] if args.verificar else 0

if __name__ == "__main__":
    raise SystemExit(main())
