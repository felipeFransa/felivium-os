#!/usr/bin/env python3
"""Prepare a portable catalogue for verified dArkOSen 11112026 runtime paths."""
import argparse
import hashlib
import json
import re
import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path, PurePosixPath

from importar_emulationstation import make_catalog, mapping, xml

PROFILE = {
    "psx": ("retroarch32","pcsx_rearmed_rumble","d9c0e065f1ce80cd50e75af5579a3195aa7fe71b9a8a773474d5163dfb394335"),
    "gba": ("retroarch","mgba","4169fa6cbbc7fbb04573ed9ef7ca0fb45b9ad5c2c91ac5d7fb71e0643b2260f9"),
    "gb": ("retroarch","gambatte","08c810ab967abb8c1ac7c24a20a8a8c3fc6dad63ce9cfa60ca0c356ff0e17284"),
    "gbc": ("retroarch","gambatte","08c810ab967abb8c1ac7c24a20a8a8c3fc6dad63ce9cfa60ca0c356ff0e17284"),
    "nes": ("retroarch","nestopia","08566ae79e6f84fac21cda07e907f92816f7917da749785432c04af0a1a01dfe"),
    "snes": ("retroarch","snes9x","6c9836c50fdacbc138d5e2ca7b09e06e1e0b3d368cad213688b7bbd82001fc52"),
}
RUNNERS = {
    "retroarch": "6fa250b1fe210d6621860c54831e7976e34a2be104be468207180814c89c06a0",
    "retroarch32": "b06efbbe6f2c0db50dcd775c02ed754242462050969eec2378d921b7b5147586",
}

def verified(root, name, expected):
    path = (root / name.lstrip("/")).resolve(strict=True)
    if not path.is_relative_to(root) or not path.is_file():
        raise ValueError(f"Arquivo impróprio no runtime: {name}")
    with path.open("rb") as stream:
        actual = hashlib.file_digest(stream,"sha256").hexdigest()
    if actual != expected:
        raise ValueError(f"Arquivo não coincide com a release 11112026: {name}")
    return path

def generate(systems_file, root, maps, gamelists, out, no_art):
    if any(str(prefix) not in {"/roms","/roms2"} for prefix, _ in maps):
        raise ValueError("Somente os mapeamentos /roms e /roms2 são aceitos")
    if len({key for key,_ in maps}) != len(maps):
        raise ValueError("Mapeamento repetido")
    if out.exists() or out.is_symlink() or any(out.is_relative_to(path) for _,path in maps) or (gamelists and out.is_relative_to(gamelists)):
        raise ValueError("Saída deve ser nova e fora das origens")
    names = set()
    systems = ET.Element("systemList")
    original = xml(systems_file)
    if original.tag != "systemList":
        raise ValueError("XML não é uma lista de sistemas")
    for entry in original.findall("system"):
        name = entry.findtext("name")
        path = (entry.findtext("path") or "").rstrip("/")
        if name not in PROFILE or path not in {f"/roms/{name}",f"/roms2/{name}"}:
            continue
        if name in names:
            raise ValueError(f"Dois caminhos para {name}; selecione o es_systems.cfg ativo")
        names.add(name)
        node = ET.SubElement(systems, "system")
        for tag, value in (("name",name),("path",path),("extension",entry.findtext("extension") or "")):
            ET.SubElement(node,tag).text = value
    if not names:
        raise ValueError("Nenhuma plataforma reconhecida")
    cores, routes = {}, {}
    for name in sorted(names):
        runner, core_name, digest = PROFILE[name]
        verified(root, "/opt/retroarch/bin/"+runner, RUNNERS[runner])
        mode = "darkosen32" if runner == "retroarch32" else "darkosen"
        core = f"/home/ark/.config/{runner}/cores/{core_name}_libretro.so"
        cores[name] = (verified(root,core,digest), mode)
        routes[name] = core
    with tempfile.TemporaryDirectory(prefix=".felivium-darkosen-",dir=out.parent) as t:
        temp = Path(t)
        safe_xml = temp/"systems.xml"
        ET.ElementTree(systems).write(safe_xml,encoding="utf-8")
        result = temp/"resultado"
        result.mkdir()
        stats = make_catalog(safe_xml,maps,gamelists,cores,{},False,no_art,result)
        catalogue = result/"catalogo.json"
        manifest = json.loads(catalogue.read_text())
        inventory = json.loads((result/"inventario.json").read_text())
        index = {entry["id"]: entry for entry in inventory["entradas"]}
        for game in manifest["games"]:
            if game["launch"]["kind"] != "retroarch":
                continue
            entry = index[game["id"]]
            rom = PurePosixPath(entry["caminho_original"])
            if not rom.is_absolute() or ".." in rom.parts or rom.parts[1] not in {"roms","roms2"}:
                raise ValueError("Caminho de jogo fora do perfil")
            game["launch"].update(rom=str(rom),core=routes[entry["sistema"]])
        catalogue.write_text(json.dumps(manifest,ensure_ascii=False,separators=(",",":"))+"\n")
        # Ship only runtime files. Do not leak PC paths from the offline inventory.
        (result/"inventario.json").unlink()
        assets = result/"assets"
        assets.mkdir()
        (assets/"retroarch-felivium.cfg").write_text('config_save_on_exit = "false"\n')
        # Reserve final directory atomically; not an install or device-write step.
        out.mkdir(mode=0o700)
        for item in result.iterdir():
            item.rename(out/item.name)
        return stats

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sistemas", type=Path, required=True)
    parser.add_argument("--runtime", type=Path, required=True, help="Extração offline da raiz oficial para conferir hashes")
    parser.add_argument("--map", type=mapping, action="append", required=True)
    parser.add_argument("--gamelists", type=Path)
    parser.add_argument("--saida", type=Path, required=True)
    parser.add_argument("--sem-capas", action="store_true")
    args=parser.parse_args()
    try:
        print(json.dumps(generate(args.sistemas,args.runtime.resolve(strict=True),args.map,
                                  args.gamelists.resolve(strict=True) if args.gamelists else None,
                                  args.saida.parent.resolve(strict=True)/args.saida.name,
                                  args.sem_capas),ensure_ascii=False))
    except (OSError, ValueError, ET.ParseError) as e:
        parser.error(str(e))

if __name__ == "__main__":
    main()
