#!/usr/bin/env python3
"""Monta uma imagem candidata de boot direto, nunca escreve em um disco/cartão."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

BASE_HASH = "761a96bcb1002875362f8e7226c2aa489fd4119e48523fb1e70f82c52c366d92"
OFFSET, LENGTH = 16777216, 104857600
FIRSTBOOT = b"#!/bin/bash\n/boot/expandtoexfat.sh > /dev/tty1 2>&1\n"
WRAPPER = '''#!/bin/sh
# Mesmo serviço/user/environment do EmulationStation original.
set -u
original=/usr/bin/emulationstation/emulationstation.sh
# A expansão inicial do dArkOSen pode envolver mais de um reboot.
if [ -e /boot/FELIVIUM-STOCK ] || [ -e /boot/firstboot.sh ]; then
    exec "$original" "$@"
fi
cd /opt/felivium || exec "$original" "$@"
export FELIVIUM_RUNTIME=r36h TERM=linux
if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
    r="/run/user/$(id -u)"
    [ ! -d "$r" ] || export XDG_RUNTIME_DIR="$r"
fi
if [ -r /roms/felivium/catalogo.json ]; then
    /opt/felivium/felivium-launcher --catalog /roms/felivium/catalogo.json
else
    /opt/felivium/felivium-launcher
fi
# Saída voluntária ou falha: o frontend de recuperação continua disponível.
exec "$original" "$@"
'''
UNIT = '''[Service]
ExecStart=
ExecStart=/opt/felivium/iniciar.sh
'''
HOOK = '''#!/bin/bash
# Antes da expansão original, copie os arquivos já incorporados à imagem.
# Sem pacote válido ou se a instalação falhar, firstboot continua normalmente.
felivium_stage=/boot/felivium
(
    set -eu
    if [ -f /boot/FELIVIUM-STOCK ]; then exit 0; fi
    if [ -x /opt/felivium/felivium-launcher ] &&
       [ -f /etc/systemd/system/emulationstation.service.d/90-felivium.conf ] &&
       { [ ! -f "$felivium_stage/RETROARCH.ELF" ] || [ -x /opt/felivium/retroarch-felivium ]; }; then exit 0; fi
    cd "$felivium_stage"
    sha256sum --quiet -c SHA256SUMS
    install -d -m 0755 /opt/felivium /etc/systemd/system/emulationstation.service.d
    install -m 0755 FELIVIUM.ELF /opt/felivium/felivium-launcher.new
    mv -f /opt/felivium/felivium-launcher.new /opt/felivium/felivium-launcher
    if [ -f RETROARCH.ELF ]; then
        install -m 0755 RETROARCH.ELF /opt/felivium/retroarch-felivium.new
        mv -f /opt/felivium/retroarch-felivium.new /opt/felivium/retroarch-felivium
    fi
    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new
    mv -f /opt/felivium/iniciar.sh.new /opt/felivium/iniciar.sh
    install -m 0644 90-felivium.conf /etc/systemd/system/emulationstation.service.d/90-felivium.conf.new
    mv -f /etc/systemd/system/emulationstation.service.d/90-felivium.conf.new /etc/systemd/system/emulationstation.service.d/90-felivium.conf
) || printf '%s\\n' 'Felivium: pacote não aplicado; foi mantido o boot original.' >&2
/boot/expandtoexfat.sh > /dev/tty1 2>&1
'''

def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def ordinary(p):
    return p.is_file() and not p.is_symlink()

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for flag in ("base","binario","mtools","saida"):
        parser.add_argument("--"+flag,type=Path,required=True)
    parser.add_argument("--retroarch-felivium",type=Path)
    a=parser.parse_args()
    if not all(ordinary(x) for x in (a.base,a.binario,a.mtools)):
        parser.error("use arquivos comuns, não links nem dispositivos")
    if a.saida.suffix!=".img" or a.saida.exists() or a.saida.is_symlink():
        parser.error("a saída precisa ser um .img novo")
    for binary in filter(None,(a.binario,a.retroarch_felivium)):
        if not ordinary(binary):
            parser.error("o executável tem de ser um arquivo comum")
        with binary.open("rb") as b:
            h=b.read(20)
        if h[:6]!=b"\x7fELF\x02\x01" or h[18:20]!=b"\xb7\x00":
            parser.error("binário não é um ELF ARM64")
    if digest(a.base)!=BASE_HASH:
        parser.error("imagem não corresponde à dArkOSen 11112026 original")
    with tempfile.TemporaryDirectory(prefix=".felivium-img-",dir=a.saida.parent) as tmp:
        work=Path(tmp)
        boot=work/"boot.fat"
        image=work/"felivium.img"
        with a.base.open("rb") as src, boot.open("xb") as dst:
            src.seek(OFFSET)
            dst.write(src.read(LENGTH))
        if boot.stat().st_size!=LENGTH: raise ValueError("partição FAT truncada")
        def m(tool,*args):
            executable=a.mtools.absolute().with_name(tool)
            if not executable.samefile(a.mtools): raise ValueError("subcomando mtools não corresponde ao binário informado")
            return subprocess.check_output([executable,"-i",str(boot),*map(str,args)],env={**os.environ,"MTOOLSRC":"/dev/null"})
        original=work/"firstboot-original.sh"
        m("mcopy","::/firstboot.sh",original)
        if original.read_bytes().rstrip(b"\r\n")!=FIRSTBOOT.rstrip(b"\r\n"):
            raise ValueError("firstboot não corresponde ao previsto")
        files={"FELIVIUM.ELF":a.binario.read_bytes(),"iniciar.sh":WRAPPER.encode(),"90-felivium.conf":UNIT.encode()}
        if a.retroarch_felivium:
            files["RETROARCH.ELF"]=a.retroarch_felivium.read_bytes()
        files["SHA256SUMS"]="".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name,data in files.items()).encode()
        m("mmd","::/felivium")
        for name,data in files.items():
            local=work/name
            local.write_bytes(data)
            m("mcopy",local,"::/felivium/"+name)
        hook=work/"firstboot.sh"
        hook.write_text(HOOK)
        subprocess.run(["bash","-n",hook],check=True)
        subprocess.run(["sh","-n",work/"iniciar.sh"],check=True)
        m("mcopy","-o",hook,"::/firstboot.sh")
        for name,data in {"firstboot.sh":HOOK.encode(),**{"felivium/"+n:d for n,d in files.items()}}.items():
            verification=work/"verify"
            if verification.exists():verification.unlink()
            m("mcopy","::/"+name,verification)
            if verification.read_bytes()!=data: raise ValueError("falha verificando "+name)
        if boot.stat().st_size!=LENGTH: raise ValueError("FAT alterou o tamanho")
        subprocess.run(["cp","--reflink=auto","--sparse=always","--",a.base,image],check=True)
        with image.open("r+b") as dst, boot.open("rb") as src:
            dst.seek(OFFSET)
            shutil.copyfileobj(src,dst)
            dst.flush()
            os.fsync(dst.fileno())
        with image.open("rb") as output, a.base.open("rb") as original_img:
            for offset,length in ((0,OFFSET),(OFFSET+LENGTH,a.base.stat().st_size-OFFSET-LENGTH)):
                output.seek(offset);original_img.seek(offset)
                while length:
                    n=min(8*1024*1024,length)
                    if output.read(n)!=original_img.read(n):raise ValueError("região externa à FAT foi alterada")
                    length-=n
            output.seek(OFFSET)
            if hashlib.sha256(output.read(LENGTH)).hexdigest()!=digest(boot): raise ValueError("FAT da saída inválida")
        os.link(image,a.saida)
    print(f"{digest(a.saida)}  {a.saida.name}")

if __name__=="__main__":
    main()
