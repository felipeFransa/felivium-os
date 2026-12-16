#!/usr/bin/env python3
"""Inspect a regular dArkOSen disk image offline. No mount, root access or binary execution."""
import argparse
import hashlib
import json
import posixpath
import re
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT_DIRS = ("/usr/local/lib/aarch64-linux-gnu", "/usr/local/lib", "/usr/lib/aarch64-linux-gnu",
             "/lib/aarch64-linux-gnu", "/lib", "/usr/lib")
LIBS = {
    "sdl2": ("libSDL2-2.0.so.0", "libSDL2.so"),
    "libc": ("libc.so.6",),
    "loader": ("ld-linux-aarch64.so.1",),
}


def tool(args, check=True):
    return subprocess.run([str(a) for a in args], check=check, capture_output=True,
                          text=True, encoding="utf-8", errors="replace", timeout=45).stdout


def layout(image):
    if image.is_symlink() or not image.is_file() or image.suffix.lower()!=".img":
        raise ValueError("Forneça um arquivo .img local comum, não um link/dispositivo.")
    table=json.loads(tool(["/usr/sbin/sfdisk","--json",image]))["partitiontable"]
    sector=table.get("sectorsize",512)
    if not isinstance(sector,int) or sector not in {512,4096}:
        raise ValueError("Tamanho de setor inesperado")
    total=image.stat().st_size
    parts=[]
    with image.open("rb") as f:
        for part in table["partitions"]:
            offset,length=part["start"]*sector,part["size"]*sector
            if offset<sector or length<4096 or offset+length>total:
                raise ValueError("Partição fora dos limites da imagem")
            f.seek(offset+1080)
            sig=f.read(2)
            f.seek(offset+510)
            marker=f.read(2)
            f.seek(offset+82)
            label=f.read(8)
            f.seek(offset+54)
            small=f.read(8)
            f.seek(offset+0x10040)
            btrfs=f.read(8)==b"_BHRfS_M"
            kind=("ext" if sig==b"\x53\xef" else "btrfs" if btrfs else "fat"
                  if marker==b"\x55\xaa" and (label.startswith(b"FAT") or small.startswith(b"FAT")) else None)
            parts.append((offset,length,kind))
    return parts


def sparse_copy(image, offset, length, dest):
    chunk_size=2*1024*1024
    full_zero=b"\0"*chunk_size
    with image.open("rb") as source, dest.open("xb") as out:
        source.seek(offset)
        todo=length
        while todo:
            chunk=source.read(min(todo,chunk_size))
            if not chunk:
                raise ValueError("Imagem truncada durante leitura")
            if chunk==full_zero or (len(chunk)<chunk_size and not chunk.strip(b"\0")):
                out.seek(len(chunk),1)
            else:
                out.write(chunk)
            todo-=len(chunk)
        out.truncate(length)


def fs_cmd(partition, instruction):
    return tool(["/usr/sbin/debugfs","-R",instruction,partition],check=False)


def resolve_file(partition, name):
    for _ in range(10):
        stat=fs_cmd(partition,"stat "+name)
        if "Type: regular" in stat:
            return name
        match=re.search(r'Fast link dest: "([^"]+)"',stat)
        if not match:
            return None
        target=match[1]
        name=posixpath.normpath(posixpath.join(posixpath.dirname(name),target))
        if not name.startswith("/") or not re.fullmatch(r"/[A-Za-z0-9._+/-]+",name):
            return None
    return None


def safe_within(root, name):
    path=root/name.lstrip("/")
    for _ in range(12):
        # Resolve each component inside the extracted image, including top-level /lib.
        parts=path.relative_to(root).parts
        current=root
        for index,part in enumerate(parts):
            current=current/part
            if current.is_symlink():
                dest=os.readlink(current)
                obj=root/dest.lstrip("/") if dest.startswith("/") else current.parent/dest
                path=Path(os.path.normpath(obj.joinpath(*parts[index+1:])))
                if not path.is_relative_to(root): return None
                break
        else:
            return current if current.is_file() else None
    return None


def btrfs_runtime(binary,part,work,out):
    if binary is None:
        print("Partição Btrfs detectada. Indique --btrfs /caminho/do/btrfs para ler sem montar.")
        return None
    tree=work/"btrfs-restauracao"
    tree.mkdir()
    pattern=r"^/(|etc(|/os-release)|usr(|/lib(|/os-release|/aarch64-linux-gnu(|/libSDL2[^/]*|/libc[.-][^/]*|/ld-linux-aarch64[.]so[.]1|/ld-[^/]*[.]so))|/local(|/lib(|/libSDL2[^/]*|/aarch64-linux-gnu(|/libSDL2[^/]*)))))$"
    tool([binary,"restore","-S","--path-regex",pattern,part,tree])
    os_file=safe_within(tree,"/etc/os-release") or safe_within(tree,"/usr/lib/os-release")
    if not os_file:return None
    libs={}
    for key,variants in LIBS.items():
        for folder in ROOT_DIRS:
            source=next((p for name in variants if (p:=safe_within(tree,folder+"/"+name))),None)
            if source:break
        if source is None:continue
        with source.open("rb") as f:head=f.read(20)
        if len(head)!=20 or head[:6]!=b"\x7fELF\x02\x01" or int.from_bytes(head[18:20],"little")!=183:continue
        dest=out/(key+".elf")
        with source.open("rb") as src,dest.open("xb") as dst:shutil.copyfileobj(src,dst)
        libs[key]={"caminho_na_imagem":"/"+source.relative_to(tree).as_posix(),"arquivo":dest.name,
                   "sha256":hashlib.sha256(dest.read_bytes()).hexdigest()}
    return {"os_release":os_file.read_text(),"bibliotecas":libs}


def export_runtime(image,out,btrfs=None):
    if out.exists() or out.is_symlink():
        raise ValueError("A saída precisa ser nova.")
    parts=layout(image)
    with tempfile.TemporaryDirectory(prefix="felivium-img-", dir=out.parent) as work:
        work=Path(work)
        out.mkdir()
        boot_done=False
        runtime=None
        for number,(offset,length,kind) in enumerate(parts,1):
            if kind=="fat" and not boot_done and length < 384*1024**2:
                fat=work/"boot.fat"
                sparse_copy(image,offset,length,fat)
                # Extract only specified metadata from the static filesystem.
                dest=out/"boot"
                dest.mkdir()
                result=subprocess.run(["7z","x","-y",f"-o{dest}",str(fat),"boot.ini",
                    "dtb/r36s/*ProMax*/boot.ini","dtb/r36s/*ProMax*/*.dtb","dtb/images/1024/logo.bmp"],
                    capture_output=True,timeout=60)
                boot_done=result.returncode==0 and (dest/"dtb").exists()
            if kind=="btrfs" and runtime is None:
                if btrfs is None:
                    print("Partição Btrfs detectada; use --btrfs para extrair a raiz offline.")
                    continue
                part=work/f"part-{number}.btrfs"
                sparse_copy(image,offset,length,part)
                found=btrfs_runtime(btrfs,part,work,out)
                if found is not None: runtime={"particao":number,**found}
                part.unlink()
                continue
            if kind!="ext" or runtime is not None:continue
            ext=work/f"part-{number}.ext"
            sparse_copy(image,offset,length,ext)
            os_release=resolve_file(ext,"/etc/os-release") or resolve_file(ext,"/usr/lib/os-release")
            distro=fs_cmd(ext,"cat "+os_release).strip() if os_release else ""
            if not distro:
                ext.unlink()
                continue
            libs={}
            for key,variants in LIBS.items():
                for folder in ROOT_DIRS:
                    found=next((candidate for suffix in variants
                        if (candidate:=resolve_file(ext,folder+"/"+suffix))),None)
                    if found:break
                if not found:
                    continue
                filename=out/(key+".elf")
                if '"' in str(filename) or '\n' in str(filename):
                    raise ValueError("Caminho de saída não suportado")
                fs_cmd(ext,"dump "+found+" "+'"'+str(filename)+'"')
                if filename.is_file():
                    with filename.open("rb") as f:
                        head=f.read(20)
                    if len(head)==20 and head[:6]==b"\x7fELF\x02\x01" and int.from_bytes(head[18:20],"little")==183:
                        libs[key]={"caminho_na_imagem":found,"arquivo":filename.name,
                                   "sha256":hashlib.sha256(filename.read_bytes()).hexdigest()}
            runtime={"particao":number,"os_release":distro,"bibliotecas":libs}
            ext.unlink()
        result={"particoes":parts,"boot_extraido":boot_done,"runtime":runtime}
        (out/"runtime.json").write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n")
        if not runtime or not runtime["bibliotecas"].keys()>={"sdl2","libc","loader"}:
            print(json.dumps(result,ensure_ascii=False,indent=2))
            raise ValueError("Ausência de bibliotecas suficientes para verificar a ABI da imagem")
        return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--imagem",required=True,type=Path)
    p.add_argument("--saida",required=True,type=Path)
    p.add_argument("--btrfs",type=Path,help="binário btrfs-progs do host, apenas restore em arquivo local")
    args=p.parse_args()
    try:
        result=export_runtime(args.imagem.absolute(),args.saida.absolute(),args.btrfs.resolve(strict=True) if args.btrfs else None)
        print(json.dumps(result,ensure_ascii=False,indent=2))
    except (OSError,ValueError,subprocess.SubprocessError,KeyError) as err:
        p.error(str(err))


if __name__=="__main__":
    main()
