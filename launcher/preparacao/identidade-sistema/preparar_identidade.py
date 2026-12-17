#!/usr/bin/env python3
"""Gera os textos e as artes do Felivium em uma pasta nova, sem montar a imagem."""
import argparse
from hashlib import sha256
import io
import os
from pathlib import Path
import stat
import struct
import subprocess
import tempfile

from PIL import Image, ImageOps

BOOT_OFFSET = 16_777_216
EXPAND_SHA = "acbd9e988fea5cd09fcad956a0b21811fc4eccbf89c9a6b1de16df882b048bb3"
STOCK_PLYMOUTH_SHA = "ef955c2859d79ae17c70d5c8f8ba22bb4c7666b0fab369bb169960fe4f8a349c"
ART = {
    "logo.bmp":"e90d03e90cf7a48db3fc954beaa53b9d26fa48f30c31a4db087ee7248609df5c",
    "low_battery.bmp":"aea4a22e6b82e096d42568e895bc3e9d62cd8b5debc51d2bda0d2a21e3cebea8",
}
TARGETS = {1024:(1024,768), 640:(640,480), 720:(720,720), 1280:(720,1280)}
LABELS = (
    ("EASYROMS partition expansion and conversion to exfat in process.  The device will now reboot to continue the process...",
     "Preparando a área de jogos do Felivium. O console vai reiniciar para continuar."),
    ("Firstboot setup of dArkOSen","Felivium OS | Primeira inicialização"),
    ("Expanding rootfs and exfat partitions.  Please wait...",
     "Preparando a área do sistema e dos jogos. Aguarde..."),
    ("Completed expansion of root filesystem and EASYROMS partition and conversion to exfat. The system will now reboot and load dArkOSen.",
     "Preparação concluída. O console vai reiniciar e abrir o Felivium OS."),
    ("EASYROMS partition expansion and conversion to exfat failed for an unknown reason.  Please expand the partition using an alternative tool such as Minitool Partition Wizard.  System will reboot and load dArkOSen now.",
     "Não consegui preparar a área de jogos. O console vai reiniciar. Não formate o cartão; consulte a recuperação do Felivium."),
)


def hash_bytes(data):
    return sha256(data).hexdigest()


def expand(data):
    if hash_bytes(data) != EXPAND_SHA:
        raise ValueError("expansor diferente do firmware auditado")
    original = data.decode("utf-8")
    changed = original
    for old,new in LABELS:
        if changed.count(old) != 1:
            raise ValueError("mensagem original não localizada uma única vez")
        changed = changed.replace(old,new)
    inverse = changed
    for old,new in reversed(LABELS):
        inverse = inverse.replace(new,old)
    if inverse != original:
        raise ValueError("alguma operação do expansor foi alterada")
    subprocess.run(["/bin/bash","-n"],input=changed.encode("utf-8"),check=True)
    return changed.encode("utf-8")


def image_bounds(raw, dimensions):
    if (raw[:2] != b"BM" or struct.unpack_from("<I",raw,10)!=(54,)
            or struct.unpack_from("<IiiHHI",raw,14)!=(40,*dimensions,1,24,0)
            or struct.unpack_from("<I",raw,2)!=(len(raw),)):
        raise ValueError("BMP incompatível com o formato de boot")
    return Image.open(io.BytesIO(raw)).convert("RGB")


def artwork(raw, dimensions):
    im=image_bounds(raw,(1024,768))
    if dimensions == im.size:
        return raw
    resized=ImageOps.contain(im,dimensions,Image.Resampling.LANCZOS)
    # The empty edges use the source's same solid, dark Felivium background.
    result=Image.new("RGB",dimensions,im.getpixel((0,0)))
    result.paste(resized,((result.width-resized.width)//2,(result.height-resized.height)//2))
    buffer=io.BytesIO()
    result.save(buffer,format="BMP")
    image_bounds(buffer.getvalue(),dimensions)
    return buffer.getvalue()


def materialize(base,mtype,plymouth,output):
    if (not stat.S_ISREG(base.lstat().st_mode) or not stat.S_ISREG(plymouth.lstat().st_mode)
            or os.path.lexists(output)):
        raise ValueError("use imagem e tema comuns e uma saída nova")
    cfg=plymouth.read_bytes()
    if hash_bytes(cfg)!=STOCK_PLYMOUTH_SHA or cfg!=b"title=dArkOSen (11112026)\n":
        raise ValueError("tema base diferente do tema auditado")

    def get(name):
        return subprocess.check_output([mtype,"-i",f"{base}@@{BOOT_OFFSET}","::/"+name],
                                       env={**os.environ,"MTOOLSRC":"/dev/null"})

    files={"BOOT/expandtoexfat.sh": expand(get("expandtoexfat.sh")),
           "rootfs/usr/share/plymouth/themes/text.plymouth": b"title=Felivium OS\n"}
    for name,h in ART.items():
        data=get(name)
        if hash_bytes(data)!=h:
            raise ValueError("não é a arte principal já aprovada do Felivium")
        for folder,dimensions in TARGETS.items():
            path=f"dtb/images/{folder}/{name}"
            image_bounds(get(path),dimensions)
            files["BOOT/"+path]=artwork(data,dimensions)
    files["SHA256SUMS"]= "".join(
        f"{hash_bytes(raw)}  {name}\n" for name,raw in sorted(files.items())
    ).encode("ascii")
    with tempfile.TemporaryDirectory(prefix=".identidade-",dir=output.parent) as temp:
        stage=Path(temp)/"saida"
        stage.mkdir()
        for name,raw in files.items():
            d=stage/name
            d.parent.mkdir(parents=True,exist_ok=True)
            d.write_bytes(raw)
        # Exclusively create output; never replace a production file or directory.
        output.mkdir()
        for entry in stage.iterdir():
            entry.rename(output/entry.name)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for key in ("imagem","mtype","plymouth-original","saida-nova"):
        p.add_argument("--"+key,type=Path,required=True)
    a=p.parse_args()
    try:
        materialize(a.imagem,a.mtype,a.plymouth_original,a.saida_nova)
    except (OSError,ValueError,subprocess.CalledProcessError) as exc:
        p.error(str(exc))
