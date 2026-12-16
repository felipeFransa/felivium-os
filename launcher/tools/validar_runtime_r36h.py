#!/usr/bin/env python3
"""Check Felivium ELF against runtime libraries extracted from the verified target image."""
import argparse
import re
import subprocess
from pathlib import Path


def readelf(option, path):
    return subprocess.check_output(["/usr/bin/readelf","-W",option,str(path)],
                                   text=True, stderr=subprocess.PIPE, timeout=15)


def arm64(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"arquivo ELF local obrigatório: {path}")
    meta=readelf("--file-header",path)
    if not re.search(r"Machine:\s+AArch64",meta) or not re.search(r"Class:\s+ELF64",meta):
        raise ValueError(f"arquivo não é ARM64: {path}")


def symbols(path, defined):
    symbols=set()
    for line in readelf("--dyn-syms",path).splitlines():
        parts=line.split()
        if len(parts)>=8 and re.fullmatch(r"\d+:",parts[0]) and (parts[6]!="UND")==defined:
            if defined and parts[4] not in {"GLOBAL","WEAK","UNIQUE"}:continue
            symbols.add(parts[7].replace("@@","@"))
    return symbols


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binario",required=True,type=Path)
    p.add_argument("--runtime",required=True,type=Path)
    args=p.parse_args()
    binary=args.binario
    try:
        sdl=args.runtime/"sdl2.elf"
        libc=args.runtime/"libc.elf"
        loader=args.runtime/"loader.elf"
        for file in (binary,sdl,libc,loader): arm64(file)
        program=readelf("--program-headers",binary)
        if "ld-linux-aarch64.so.1" not in program:
            raise ValueError("o interpretador ELF não é o loader Linux ARM64 esperado")
        needed=re.findall(r"Shared library:\s*\[([^\]]+)\]",readelf("--dynamic",binary))
        actual_sdl=re.search(r"Library soname:\s*\[([^\]]+)\]",readelf("--dynamic",sdl))
        if not actual_sdl or actual_sdl[1] not in needed:
            raise ValueError("o SONAME SDL2 do binário difere da imagem")
        required=symbols(binary,False)
        device_sdl=symbols(sdl,True)
        missing_sdl=sorted(n for n in required if n.startswith("SDL_") and
                           not any(x==n or x.split("@",1)[0]==n for x in device_sdl))
        versions=set(re.findall(r"\bGLIBC_\d+(?:\.\d+)+\b",readelf("--version-info",binary)))
        provided=set(re.findall(r"\bGLIBC_\d+(?:\.\d+)+\b",readelf("--version-info",libc)))
        missing_versions=sorted(versions-provided)
        if missing_sdl or missing_versions:
            raise ValueError(f"SDL2 faltam: {missing_sdl}; glibc faltam: {missing_versions}")
        print("ELF AArch64 e loader compatíveis; SONAME e símbolos SDL2 presentes na imagem.")
        print("Dependências diretas:",", ".join(needed))
        print("Versões GLIBC requeridas:",", ".join(sorted(versions,key=lambda v:tuple(map(int,v[6:].split("."))))))
        print("Verificação estática. Não prova boot, DRM/EGL, controle, áudio ou jogos no R36H.")
    except (ValueError,OSError,subprocess.SubprocessError) as err:
        p.error(str(err))


if __name__=="__main__":
    main()
