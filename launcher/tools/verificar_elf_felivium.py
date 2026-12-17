"""Verificação de arquitetura usada ao preparar binários para a imagem."""
import re
import subprocess
from integrar_pokemon_imagem import regular

def check_elf(path, machine):
    if not regular(path): raise ValueError(f"binário ausente: {path.name}")
    out=subprocess.check_output(["readelf","-h","-l",path],text=True)
    if not re.search(rf"Machine:\s+{machine}\s*$",out,re.M):
        raise ValueError(f"arquitetura diferente de {machine}: {path.name}")
    ld="ld-linux-armhf.so.3" if machine=="ARM" else "ld-linux-aarch64.so.1"
    if f"/lib/{ld}" not in out: raise ValueError(f"carregador divergente: {path.name}")
    if machine=="ARM" and "hard-float ABI" not in out:
        raise ValueError("RetroArch de PS1 não é ARMHF")
