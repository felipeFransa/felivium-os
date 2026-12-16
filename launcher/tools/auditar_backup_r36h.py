#!/usr/bin/env python3
"""Inventário local do R36H, sem montar ou alterar o backup."""
import argparse
import collections
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess

SYSTEM_FILES = (
    "etc/os-release", "usr/lib/os-release", "etc/fstab",
    "etc/systemd/system/emulationstation.service",
    "usr/bin/emulationstation/emulationstation.sh",
    "usr/bin/emulationstation/emulationstation",
    "usr/local/bin/retroarch", "opt/retroarch/bin/retroarch",
    "home/ark/.emulationstation/es_systems.cfg",
    "etc/emulationstation/es_systems.cfg",
    "home/ark/.config/retroarch/retroarch.cfg",
)
VERSIONS = ("ID", "VERSION_ID", "VERSION_CODENAME", "PRETTY_NAME")
PATH_SETTINGS = ("savefile_directory", "savestate_directory", "system_directory", "libretro_directory")
CORE_ROOTS = ("opt/retroarch", "home/ark/.config/retroarch", "usr/lib/aarch64-linux-gnu/libretro")
SAVES = {".srm", ".sav", ".eep", ".rtc", ".mcr", ".mcd"}

def local_file(root, rel):
    p = root
    for part in Path(rel).parts:
        p = p / part
        if p.is_symlink():
            return None
    return p if p.is_file() else None

def text_fields(root, rel, keys):
    path = local_file(root, rel)
    if not path:
        return {}
    with path.open("rb") as stream:
        blob = stream.read(256 * 1024)
    values = {}
    for line in blob.decode("utf-8", "replace").splitlines():
        key, sep, value = line.partition("=")
        key = key.strip()
        value = value.strip().strip('"').strip("'")
        if sep and key in keys and value.isprintable() and len(value) <= 240:
            values[key] = value
    return values

def architecture(path):
    with path.open("rb") as stream:
        head = stream.read(20)
    if len(head) < 20 or head[:4] != b"\x7fELF" or head[5] not in (1, 2):
        return None
    machine = int.from_bytes(head[18:20], "little" if head[5] == 1 else "big")
    return {40: "ARM", 62: "x86-64", 183: "AArch64"}.get(machine, f"ELF machine {machine}")

def files_in(root, errors):
    def onerror(error):
        errors.append(str(error))
    for directory, subdirs, names in os.walk(root, followlinks=False, onerror=onerror):
        here = Path(directory)
        subdirs[:] = [d for d in subdirs if not (here / d).is_symlink()]
        for name in names:
            path = here / name
            if not path.is_symlink() and path.is_file():
                yield path

def inventory(rootfs, boot, roms):
    report = {"modo": "somente leitura", "sistema": {}, "boot": {}, "jogos": []}
    errors = []
    if rootfs:
        root = rootfs
        system = report["sistema"]
        system["versao"] = text_fields(root, "etc/os-release", VERSIONS) or text_fields(root, "usr/lib/os-release", VERSIONS)
        system["arquivos_presentes"] = [p for p in SYSTEM_FILES if local_file(root, p)]
        system["binarios"] = {}
        for name in ("usr/bin/emulationstation/emulationstation", "opt/retroarch/bin/retroarch"):
            if path := local_file(root, name):
                system["binarios"][name] = architecture(path)
        system["retroarch_diretorios"] = text_fields(root, "home/ark/.config/retroarch/retroarch.cfg", PATH_SETTINGS)
        system["nucleos"] = []
        for rel in CORE_ROOTS:
            folder = root / rel
            if folder.is_dir() and not any((root.joinpath(*Path(rel).parts[:i])).is_symlink() for i in range(1, len(Path(rel).parts)+1)):
                for path in files_in(folder, errors):
                    if path.name.endswith("_libretro.so"):
                        system["nucleos"].append({"arquivo": str(path.relative_to(root)), "arquitetura": architecture(path)})
    if boot:
        report["boot"]["dtbs_candidatos"] = sorted(str(p.relative_to(boot)) for p in files_in(boot, errors) if p.suffix.lower() == ".dtb")[:100]
        report["boot"]["aviso"] = "Arquivos presentes não identificam o DTB que o console realmente carregou."
    for folder in roms:
        totals = collections.Counter()
        for path in files_in(folder, errors):
            rel = path.relative_to(folder)
            system = rel.parts[0] if len(rel.parts) > 1 else "(raiz)"
            suffix = path.suffix.lower()
            parts = {p.lower() for p in rel.parts[:-1]}
            if parts & {"images", "media", "videos", "screenshots", "downloaded_images"}:
                kind = "midia"
            elif suffix in SAVES or re.fullmatch(r"\.state[0-9]*(?:\.auto)?", suffix) or ".state." in path.name.lower():
                kind = "save_ou_estado"
            elif path.name.lower() == "gamelist.xml":
                kind = "gamelist"
            elif system.lower() == "ports" and suffix == ".sh" and len(rel.parts) == 2:
                kind = "scripts_ports_nao_executados"
            else:
                kind = "outros_arquivos"
            totals[system, kind] += 1
        report["jogos"].append({"origem": str(folder), "contagem": [
            {"pasta": s, "tipo": k, "arquivos": n} for (s, k), n in sorted(totals.items())
        ]})
    if errors:
        report["avisos_de_leitura"] = errors[:20]
    return report

def sha256_file(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--imagem", type=Path, help="arquivo .img bruto (nunca o dispositivo)")
    parser.add_argument("--sha256", help="SHA-256 obtido no Mac para comparar com a imagem")
    parser.add_argument("--sistema", type=Path, help="pasta raiz Linux extraída ou montada em somente leitura")
    parser.add_argument("--boot", type=Path, help="pasta da partição de boot")
    parser.add_argument("--jogos", type=Path, action="append", default=[], help="pasta raíz de jogos; pode repetir")
    args = parser.parse_args()
    if not any((args.imagem, args.sistema, args.boot, args.jogos)):
        parser.error("forneça a imagem ou as pastas da cópia")
    if args.sha256 and (not args.imagem or not re.fullmatch("[a-fA-F0-9]{64}", args.sha256)):
        parser.error("--sha256 requer --imagem e exatamente 64 caracteres hexadecimais")
    for path in [args.sistema, args.boot, *args.jogos]:
        if path is not None and (path.is_symlink() or not path.is_dir()):
            parser.error(f"pasta inválida: {path}")
    if args.imagem and (args.imagem.is_symlink() or not args.imagem.is_file()):
        parser.error("--imagem aceita apenas arquivo regular, não dispositivo ou link")
    report = inventory(args.sistema, args.boot, args.jogos)
    if args.imagem:
        path = args.imagem.resolve()
        report["imagem"] = {"bytes": path.stat().st_size, "sha256": sha256_file(path)}
        if args.sha256:
            report["imagem"]["sha256_confere"] = report["imagem"]["sha256"] == args.sha256.lower()
        if shutil.which("fdisk"):
            proc = subprocess.run(["fdisk", "-l", "--", str(path)], capture_output=True, text=True, timeout=20)
            report["imagem"]["particoes"] = proc.stdout.splitlines()
            report["imagem"]["fdisk_status"] = proc.returncode
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 1 if report.get("imagem", {}).get("sha256_confere") is False else 0

if __name__ == "__main__":
    raise SystemExit(main())
