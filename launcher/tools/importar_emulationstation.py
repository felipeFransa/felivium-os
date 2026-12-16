#!/usr/bin/env python3
"""Import EmulationStation metadata into a fresh Felivium catalogue. Never runs XML commands."""
import argparse
import hashlib
import json
import re
import warnings
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path, PurePosixPath
from uuid import uuid4

XML_LIMIT = 24 * 1024 * 1024
ART_LIMIT = 12 * 1024 * 1024
SYSTEM_NAME = re.compile(r"[a-zA-Z0-9 _-]{1,48}\Z")
EXTENSION = re.compile(r"\.[a-zA-Z0-9]{1,12}\Z")
NAMES = {
    "gba": "GBA", "gb": "Game Boy", "gbc": "Game Boy Color", "psx": "PS1", "ps1": "PS1",
    "psp": "PSP", "ppsspp": "PSP", "snes": "SNES", "sfc": "SNES", "nes": "NES", "neogeo": "Neo Geo",
    "dreamcast": "Dreamcast", "n64": "Nintendo 64", "megadrive": "Mega Drive",
    "genesis": "Mega Drive", "ports": "Ports", "nds": "Nintendo DS", "arcade": "Arcade",
    "mame": "MAME", "fbneo": "FinalBurn Neo", "mastersystem": "Master System", "segacd": "Mega-CD",
}
CATEGORIES = {"GBA": "gba", "PS1": "ps1", "SNES": "snes", "Ports": "ports"}
PALETTE = [(47,91,73), (55,67,113), (95,59,101), (58,87,114), (105,61,65), (117,84,47)]
BASIC = {"ps1","psx","gba","gb","gbc","nes","famicom","snes","sfc"}
SCRIPT_EXTS = {".sh", ".bash", ".py", ".pl", ".lua", ".command", ".bat", ".cmd", ".exe", ".elf"}
ART_EXTS = {".png", ".jpeg", ".jpg", ".webp"}


def clean(value, length):
    return " ".join("".join(c if c.isprintable() else " " for c in (value or "")).split())[:length].strip()


def xml(path):
    if not path.is_file():
        raise ValueError(f"XML não é arquivo comum: {path}")
    with path.open("rb") as stream:
        raw = stream.read(XML_LIMIT + 1)
    if len(raw) > XML_LIMIT:
        raise ValueError(f"XML excede o limite: {path.name}")
    data = raw.decode("utf-8-sig")
    if "\0" in data or re.search(r"<!\s*(?:DOCTYPE|ENTITY)\b", data, re.I):
        raise ValueError(f"DOCTYPE/ENTITY não permitido: {path.name}")
    return ET.fromstring(data)


def virtual(value, relative_to=None):
    value = (value or "").strip()
    if not value or "\\" in value or any(not c.isprintable() for c in value):
        return None
    path = PurePosixPath(value)
    if ".." in path.parts or path.anchor == "//" or path.parts[0:1] == ("~",):
        return None
    if not path.is_absolute():
        return (relative_to / path) if relative_to is not None else None
    return path


def mounted(path, maps):
    matches = [(prefix, root) for prefix, root in maps if path.is_relative_to(prefix)]
    if not matches:
        return None
    prefix, root = max(matches, key=lambda item: len(item[0].parts))
    try:
        result = root.joinpath(*path.relative_to(prefix).parts).resolve()
    except (OSError, RuntimeError):
        return None
    return result if result.is_relative_to(root) else None


def disk_members(virtual_rom, physical, maps, system_root):
    """Return local referenced files and whether the index is safe to launch."""
    kind=virtual_rom.suffix.lower()
    if kind not in {".m3u", ".cue"}:
        return set(), True
    if not physical or not physical.is_file():
        return set(), False
    files = set()
    try:
        with physical.open("rb") as stream:
            raw = stream.read(128 * 1024 + 1)
        if len(raw) > 128 * 1024:
            return set(), False
        for line in raw.decode("utf-8-sig").splitlines():
            line=line.strip()
            if not line or line.startswith("#"):
                continue
            if kind==".cue":
                match = re.match(r'FILE\\s+(?:"([^"]+)"|([^\\s]+))\\s+\\S+',line,re.I)
                if not match:
                    if line.split()[0].upper()=="FILE":
                        return set(), False
                    continue
                line=match[1] or match[2]
            entry = PurePosixPath(line)
            # Emulator resolves references against the real playlist directory; do not
            # pass absolute or re-mapped cross-card references through to the emulator.
            if entry.is_absolute():
                return set(), False
            item = virtual(line, virtual_rom.parent)
            if not item or not item.is_relative_to(system_root):
                return set(), False
            expected = mounted(item, maps)
            if not expected or not expected.is_file() or (physical.parent / line).resolve()!=expected:
                return set(), False
            valid={".cue", ".chd", ".iso", ".pbp", ".ccd", ".gdi"} if kind==".m3u" else {".bin",".wav",".aiff",".iso",".flac",".mp3",".ogg"}
            if item.suffix.lower() not in valid or expected == physical:
                return set(), False
            if item.suffix.lower()==".cue":
                tracks,valid_cue=disk_members(item,expected,maps,system_root)
                if not valid_cue:
                    return set(), False
                files.update(tracks)
            files.add(expected)
    except (OSError, UnicodeError, RuntimeError):
        return set(), False
    return files, bool(files)

def copy_art(source, dest):
    from PIL import Image, ImageOps
    try:
        if source.stat().st_size > ART_LIMIT:
            return False
        with warnings.catch_warnings():
            warnings.simplefilter("error", Image.DecompressionBombWarning)
            with Image.open(source) as source_image:
                if source_image.width * source_image.height > 16_000_000:
                    return False
                frame = ImageOps.exif_transpose(source_image)
                frame.thumbnail((512, 512))
                dest.parent.mkdir(parents=True, exist_ok=True)
                frame.convert("RGBA").save(dest, format="PNG")
        return True
    except (OSError, ValueError, Image.DecompressionBombWarning, Image.DecompressionBombError):
        dest.unlink(missing_ok=True)
        return False


def rows_for_system(system, maps, gamelists):
    original = (system.findtext("name") or "").strip()
    key = original.lower()
    root = virtual(system.findtext("path"))
    extensions = {e.lower() for e in (system.findtext("extension") or "").split() if EXTENSION.fullmatch(e)}
    if not SYSTEM_NAME.fullmatch(key) or key not in BASIC or not root or root == PurePosixPath("/") or not extensions:
        return
    physical = mounted(root, maps)
    local_xml = mounted(root / "gamelist.xml", maps)
    extra_xml = [] if gamelists is None else [(gamelists / part / "gamelist.xml").resolve() for part in (root.name, original, key)]
    gfile = next((p for p in [local_xml, *(p for p in extra_xml if p.is_relative_to(gamelists))]
                  if p is not None and p.is_file()), None)
    if key=="snes" and root.name=="sufami":
        return
    label = clean(NAMES.get(key) or system.findtext("fullname") or key, 60)
    return key, root, physical, extensions, gfile, label


def entries_for(root, physical, extensions, gfile, maps, metadata_only, counts):
    indexed = {}
    if gfile:
        tree = xml(gfile)
        if tree.tag != "gameList":
            raise ValueError(f"Raiz gameList esperada em {gfile}")
        for entry in tree.findall("game"):
            path = virtual(entry.findtext("path"), root)
            if not path or path == root or not path.is_relative_to(root) or path.suffix.lower() not in extensions:
                counts["entradas_ignoradas"] += 1
                continue
            if path in indexed:
                counts["duplicatas"] += 1
                continue
            indexed[path] = entry
    if physical and physical.is_dir() and not metadata_only:
        import os
        for folder, children, files in os.walk(physical, followlinks=False):
            here = Path(folder)
            children[:] = [child for child in children if not child.startswith(".") and not (here/child).is_symlink()]
            for name in files:
                source = here / name
                if name.startswith(".") or source.is_symlink() or source.suffix.lower() not in extensions:
                    continue
                dest = root / PurePosixPath(source.relative_to(physical).as_posix())
                indexed.setdefault(dest, None)
                if len(indexed) > 10_000:
                    raise ValueError(f"Excesso de entradas no sistema {root}")
    multi_disc = set()
    invalid = set()
    for path, entry in indexed.items():
        if path.suffix.lower() in {".m3u", ".cue"} and not hidden(entry):
            members, enabled = disk_members(path,mounted(path, maps),maps,root)
            if enabled: multi_disc |= members
            else: invalid.add(path)
    for path, entry in sorted(indexed.items(), key=lambda item: str(item[0])):
        if hidden(entry):
            counts["ocultos"] += 1
            continue
        source = mounted(path, maps)
        if source in multi_disc and path.suffix.lower() != ".m3u":
            counts["discos_agrupados"] += 1
            continue
        if not (source and source.is_file()):
            counts["sem_arquivo"] += 1
            if not metadata_only:
                continue
            source = None
        yield path, source, entry, path not in invalid


def hidden(entry):
    return entry is not None and (entry.findtext("hidden") or "").strip().lower() in {"true", "1", "yes"}


STANDALONES = {"ps1": "duckstation", "psx": "duckstation"}


def make_catalog(systems, maps, gamelists, cores, standalone, metadata_only, no_art, temp):
    root = xml(systems)
    if root.tag != "systemList":
        raise ValueError("Raiz systemList esperada no es_systems.cfg")
    counts = Counter()
    imported = []
    manifest = []
    identities = set()
    for system in root.findall("system"):
        data = rows_for_system(system, maps, gamelists)
        if data is None:
            counts["sistemas_ignorados"] += 1
            continue
        key, sysroot, folder, exts, gfile, label = data
        if key != "ports":
            exts -= SCRIPT_EXTS
        if not exts:
            continue
        for path, source, entry, valid_content in entries_for(sysroot, folder, exts, gfile, maps, metadata_only, counts):
            identity = (key, str(source) if source is not None else str(path))
            if identity in identities:
                counts["duplicatas"] += 1
                continue
            identities.add(identity)
            game_id = "es-" + hashlib.sha256(f"{key}\0{path}".encode()).hexdigest()[:24]
            get = entry.findtext if entry is not None else lambda tag: None
            title = clean(get("name"), 100) or clean(path.stem, 100)
            if not title:
                continue
            release = re.match(r"([12]\d{3})(?:$|[-T0-9])", (get("releasedate") or "").strip())
            launch = {"kind": "unconfigured"}
            if not metadata_only and source and valid_content and path.suffix.lower() not in SCRIPT_EXTS:
                if key in cores and key != "ports":
                    core, runner = cores[key]
                    launch = {"kind": "retroarch", "rom": str(source), "core": str(core), "runner": runner}
                elif key in standalone:
                    launch = {"kind": "standalone", "app": STANDALONES[key], "rom": str(source),
                              "executable": str(standalone[key])}
            game = {"id": game_id, "title": title, "short": title[:40], "lines": [title[:24], title[24:48]],
                    "category": CATEGORIES.get(label, "other"), "platform": label,
                    "genre": clean(get("genre"), 60) or "Gênero não cadastrado",
                    "favorite": (get("favorite") or "").strip().lower() in {"true", "1", "yes"},
                    "cover": PALETTE[int(game_id[-2:], 16) % len(PALETTE)], "launch": launch, "in_library": True}
            if release:
                game["year"] = int(release[1])
            description = clean(get("desc"), 1024)
            if description:
                game["description"] = description
            if not no_art:
                for tag in ("image", "thumbnail"):
                    art = virtual(get(tag), sysroot)
                    if not art or art.suffix.lower() not in ART_EXTS:
                        continue
                    artfile = mounted(art, maps)
                    relative = Path("capas") / (game_id + ".png")
                    if artfile and artfile.is_file() and copy_art(artfile, temp / relative):
                        game["artwork"] = relative.as_posix()
                        counts["capas"] += 1
                        break
            imported.append({"id": game_id, "sistema": key, "caminho_original": str(path),
                             "arquivo_local": str(source) if source else None, "emulador_configurado": launch["kind"] != "unconfigured"})
            manifest.append(game)
            if len(manifest) > 10_000:
                raise ValueError("O catálogo Felivium aceita até 10.000 jogos")
    if not manifest:
        raise ValueError("Nenhum jogo importado. Confira os mapeamentos, extensões e listas.")
    manifest.sort(key=lambda game: (game["platform"].casefold(), game["title"].casefold(), game["id"]))
    home = sorted(manifest, key=lambda game: (game["launch"]["kind"] == "unconfigured", not game["favorite"]))
    content = json.dumps({"home": [game["id"] for game in home[:4]], "imported": True,
                          "games": manifest}, ensure_ascii=False, separators=(",", ":"))
    if len(content.encode()) > 4 * 1024 * 1024:
        raise ValueError("Catálogo excede 4 MB; importe menos plataformas ou listas")
    totals = {"jogos": len(manifest), "com_emulador_configurado": sum(g["launch"]["kind"] != "unconfigured" for g in manifest),
              "por_plataforma": dict(sorted(Counter(game["platform"] for game in manifest).items())),
              "contagens": counts}
    (temp / "catalogo.json").write_text(content + "\n", encoding="utf-8")
    (temp / "inventario.json").write_text(json.dumps({"resumo": totals, "entradas": imported}, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    return totals


def mapping(value):
    prefix, sep, local = value.partition("=")
    source = virtual(prefix)
    if not sep or not source or source == PurePosixPath("/") or not local:
        raise argparse.ArgumentTypeError("use --map /roms=/pasta/local")
    target = Path(local).expanduser().resolve()
    if not target.is_dir():
        raise argparse.ArgumentTypeError(f"Pasta não encontrada: {target}")
    return source, target


def trusted_core(value):
    key, sep, path = value.partition("=")
    core = Path(path).expanduser()
    if not sep or key not in BASIC or not core.is_absolute():
        raise argparse.ArgumentTypeError("use --retroarch-core gba=/caminho/absoluto/mgba_libretro.so")
    core = core.resolve()
    if not core.is_file() or not core.name.endswith("_libretro.so"):
        raise argparse.ArgumentTypeError("Indique um núcleo _libretro.so instalado, fora do backup não confiável")
    with core.open("rb") as stream:
        header=stream.read(20)
    if len(header)!=20 or header[:4]!=b"\x7fELF" or header[5]!=1:
        raise argparse.ArgumentTypeError("O núcleo indicado não é um ELF little-endian")
    architecture=int.from_bytes(header[18:20],"little")
    if (header[4],architecture) not in {(1,40),(2,62),(2,183)}:
        raise argparse.ArgumentTypeError("Arquitetura do núcleo não suportada pelo perfil")
    return key, (core,"retroarch32" if architecture==40 else "retroarch")


def trusted_standalone(value):
    key, sep, path = value.partition("=")
    exe = Path(path).expanduser()
    if not sep or key not in STANDALONES or not exe.is_absolute():
        raise argparse.ArgumentTypeError("use --emulador psx=/caminho/duckstationsa")
    exe = exe.resolve()
    if not exe.is_file():
        raise argparse.ArgumentTypeError("Binário independente não encontrado")
    with exe.open("rb") as stream:
        if stream.read(4) != b"\x7fELF":
            raise argparse.ArgumentTypeError("Indique um executável ELF confiável; scripts do backup não são aceitos")
    return key,exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sistemas", required=True, type=Path)
    parser.add_argument("--map", action="append", type=mapping, required=True, help="Ex.: /roms=/copia/roms; repetível")
    parser.add_argument("--gamelists", type=Path, help="Pasta opcional com <sistema>/gamelist.xml")
    parser.add_argument("--retroarch-core", action="append", type=trusted_core, default=[])
    parser.add_argument("--emulador", action="append", type=trusted_standalone, default=[], help="Executável confiável DuckStation para PS1")
    parser.add_argument("--metadata-only", action="store_true", help="Visualizar listas sem copiar ou abrir as ROMs")
    parser.add_argument("--sem-capas", action="store_true", help="Não requer Pillow")
    parser.add_argument("--saida", required=True, type=Path, help="Pasta nova, separada das origens")
    args = parser.parse_args()
    source = args.sistemas.resolve()
    extras = args.gamelists.resolve() if args.gamelists else None
    target = args.saida.parent.resolve() / args.saida.name
    if target.exists() or target.is_symlink():
        parser.error("A saída precisa ser uma pasta que ainda não existe")
    if any(target.is_relative_to(root) for _, root in args.map) or (extras and target.is_relative_to(extras)):
        parser.error("Escolha uma saída fora das pastas de origem")
    if len({prefix for prefix, _ in args.map}) != len(args.map):
        parser.error("Mapeamento virtual repetido")
    if len(dict(args.retroarch_core)) != len(args.retroarch_core) or len(dict(args.emulador)) != len(args.emulador):
        parser.error("Núcleo ou emulador de plataforma repetido")
    if dict(args.retroarch_core).keys() & dict(args.emulador).keys():
        parser.error("Escolha um núcleo ou um emulador independente por plataforma")
    if not args.sem_capas:
        try:
            import PIL  # noqa: F401
        except ImportError:
            parser.error("Pillow não está disponível; use --sem-capas ou prepare um ambiente com Pillow")
    temp = target.with_name(f".felivium-importacao-{uuid4().hex}")
    try:
        if not target.parent.is_dir():
            raise ValueError("A pasta pai da saída precisa existir")
        temp.mkdir(mode=0o700)
        totals = make_catalog(source,args.map,extras,dict(args.retroarch_core),dict(args.emulador),args.metadata_only,args.sem_capas,temp)
        # Final directory is reserved exclusively; never rename on top of a target
        # created elsewhere during the import.
        target.mkdir(mode=0o700)
        try:
            for item in temp.iterdir():
                item.rename(target / item.name)
        except OSError:
            raise ValueError(f"Falha ao finalizar pasta recém-criada: {target}") from None
        print(json.dumps(totals, ensure_ascii=False))
    except (OSError, UnicodeError, ValueError, ET.ParseError) as error:
        parser.error(str(error))
    finally:
        if temp.exists():
            import shutil
            shutil.rmtree(temp)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
