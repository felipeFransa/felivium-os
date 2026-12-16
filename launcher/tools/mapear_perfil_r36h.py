#!/usr/bin/env python3
"""Lists declared systems and visible emulator ELFs without executing anything."""
import argparse
import json
from collections import Counter
from pathlib import Path

from importar_emulationstation import xml

ARCH = {40: "ARM32", 62: "x86-64", 183: "AArch64"}
STANDALONE = {
    "Nintendo DS": ("opt/advanceddrastic/drastic", "opt/dsperate/dsperate"),
    "PS1": ("opt/duckstation/duckstationsa",),
    "Dreamcast": ("opt/flycastsa/flycast",),
    "PSP": ("opt/ppsspp/PPSSPPSDL",),
    "Nintendo 64": ("opt/mupen64plus/mupen64plus",),
    "Saturn": ("opt/yabasanshiro/yabasanshiro-pirry",),
    "Motores e computadores": ("opt/gzdoom/gzdoom", "opt/linapple/linapple", "opt/scummvm/scummvm", "opt/solarus/solarus-run"),
    "RetroArch": ("opt/retroarch/bin/retroarch", "opt/retroarch/bin/retroarch32"),
}


def artifact(root, rel):
    full=(root/rel).resolve()
    if not full.is_relative_to(root) or not full.is_file():
        return None
    with full.open("rb") as f:
        raw=f.read(128)
    if raw.startswith(b"version https://git-lfs.github.com/spec/v1"):
        kind="Ponteiro Git LFS; binário ausente"
    elif raw[:4]==b"\x7fELF" and len(raw)>=20 and raw[5] in (1,2):
        kind=ARCH.get(int.from_bytes(raw[18:20],"little" if raw[5]==1 else "big"),"ELF de outra arquitetura")
    else:
        kind="Arquivo não reconhecido como ELF"
    return {"arquivo":rel,"tipo":kind}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sistemas",type=Path,help="Cópia do es_systems.cfg; não executa <command>")
    p.add_argument("--base",type=Path,help="Checkout offline ou raiz extraída em modo somente leitura")
    args=p.parse_args()
    if not args.sistemas and not args.base:
        p.error("forneça --sistemas, --base ou ambos")
    report={}
    if args.sistemas:
        try:
            root=xml(args.sistemas)
            if root.tag!="systemList": raise ValueError("Esperado systemList")
        except (OSError, ValueError, SyntaxError) as exc:
            p.error(str(exc))
        systems=[]
        for system in root.findall("system"):
            systems.append({"id":system.findtext("name"),"nome":system.findtext("fullname"),
                            "pasta":system.findtext("path"),"extensoes":(system.findtext("extension") or "").split(),
                            "opcoes_emulador":[{"nome":em.get("name"),"nucleos":[c.text for c in em.findall("./cores/core")]}
                                               for em in system.findall("./emulators/emulator")]})
        ids=Counter(s["id"] for s in systems)
        report["perfil"]={"entradas":len(systems),"ids_distintos":len(ids),
                          "ids_repetidos":[name for name,n in ids.items() if n>1],"sistemas":systems}
    if args.base:
        root=args.base.resolve()
        if not root.is_dir() or root==Path("/"): p.error("use checkout ou raiz extraída separada; não use /")
        cores=[]
        for tree in ("retroarch","retroarch32"):
            folder=root/"home/ark/.config"/tree/"cores"
            if folder.is_dir() and folder.resolve().is_relative_to(root):
                cores.extend(filter(None,(artifact(root,p.relative_to(root).as_posix())
                                          for p in sorted(folder.glob("*_libretro.so")))))
        families={key:list(filter(None,(artifact(root,rel) for rel in candidates)))
                  for key,candidates in STANDALONE.items()}
        report["arquivos"]={"nucleos_libretro":cores,"executaveis":families}
    print(json.dumps(report,ensure_ascii=False,indent=2))


if __name__=="__main__":
    main()
