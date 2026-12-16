#!/usr/bin/env python3
"""Limita CPU/GPU ao perfil de fábrica. Atua apenas na imagem regular conhecida."""
import ctypes as C
import gzip
import hashlib
import os
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path
from integrar_pokemon_imagem import (
    ARCHIVE, BLOCK, IMG, LENGTH, MCOPY, NAME, OFFSET, SIZE, WORK,
    digest, inventory, manifest, regular, sync,
)

IMAGE_SHA="297cc6132af099ec53c00f0ec4538a30f12d58b98541e29f5e0208c5a4401caf"
DTB_SHA="77b7fc4e1d2cdf87c4db4d65ba5a5ce8387a3c363a5bacc2df05652ff0c45594"
DTB="rk3326-r45h-linux.dtb"
CPU="/cpu0-opp-table"
GPU="/gpu-opp-table"
REG="/i2c@ff180000/pmic@20/regulators/DCDC_REG2"
REMOVE={f"{CPU}/opp-{hz}" for hz in (1368000000,1416000000,1440000000,1464000000,1488000000,1512000000)}
REMOVE.add(GPU+"/opp-600000000")
CHANGE={(CPU,"rockchip,max-volt"),(REG,"regulator-max-microvolt")}

def slots(data):
    magic,size,off,so,_,ver,_,_,ss,bs=struct.unpack_from(">10I",data)
    assert magic==0xd00dfeed and ver==17 and off+bs<=size<=len(data) and so+ss<=size
    nodes={}; path=[]; stop=off+bs
    while off<stop:
        word=struct.unpack_from(">I",data,off)[0];off+=4
        if word==1:
            end=data.index(b"\x00",off,stop)
            path.append(data[off:end].decode());off=(end+4)&~3
            key="/"+"/".join(path[1:]);assert key not in nodes;nodes[key]={}
        elif word==2:
            path.pop()
        elif word==3:
            n,idx=struct.unpack_from(">II",data,off);off+=8
            assert idx<ss and off+n<=stop
            name=data[so+idx:data.index(b"\x00",so+idx,so+ss)].decode()
            nodes["/"+"/".join(path[1:])][name]=data[off:off+n]
            off=(off+n+3)&~3
        elif word==4:
            continue
        elif word==9:
            assert not path
            return nodes
        else:raise ValueError(f"token FDT inesperado: {word}")
    raise ValueError("DTB sem fim")

def u32(v):return struct.pack(">I",v)

def patch_dtb(old):
    assert hashlib.sha256(old).hexdigest()==DTB_SHA
    orig=slots(old)
    lib=C.CDLL("libfdt.so.1")
    lib.fdt_check_full.argtypes=(C.c_void_p,C.c_size_t)
    lib.fdt_path_offset.argtypes=(C.c_void_p,C.c_char_p)
    lib.fdt_nop_node.argtypes=(C.c_void_p,C.c_int)
    lib.fdt_setprop_inplace.argtypes=(C.c_void_p,C.c_int,C.c_char_p,C.c_void_p,C.c_int)
    ptr=C.create_string_buffer(old,len(old))
    assert lib.fdt_check_full(ptr,len(old))==0
    removed_ph={orig[k]["phandle"] for k in REMOVE if "phandle" in orig[k]}
    assert not removed_ph, "OPPs removidos têm identificadores; requer revisão manual"
    for key in sorted(REMOVE):
        nd=lib.fdt_path_offset(ptr,key.encode());assert nd>=0,key
        assert lib.fdt_nop_node(ptr,nd)==0,key
    for key,prop in sorted(CHANGE):
        nd=lib.fdt_path_offset(ptr,key.encode());assert nd>=0,key
        assert orig[key][prop]==u32(1400000)
        assert lib.fdt_setprop_inplace(ptr,nd,prop.encode(),u32(1350000),4)==0
    new=ptr.raw
    assert len(new)==len(old) and lib.fdt_check_full(ptr,len(new))==0
    parsed=slots(new)
    assert set(orig)-set(parsed)==REMOVE and not set(parsed)-set(orig)
    diff={(p,k) for p in parsed for k in set(orig[p])|set(parsed[p]) if orig[p].get(k)!=parsed[p].get(k)}
    assert diff==CHANGE
    assert all(parsed[p][k]==u32(1350000) for p,k in CHANGE)
    limits=[max(struct.unpack(">Q",props["opp-hz"])[0] for name,props in parsed.items()
                if name.startswith(device+"/opp-")) for device in (CPU,GPU)]
    assert limits[0]==1296000000 and limits[1]<600000000,limits
    print(f"DTB válido: CPU {limits[0]/1e6:g} MHz; GPU {limits[1]/1e6:g} MHz; tensão máxima CPU 1,35 V.",flush=True)
    print("Painel, botões, bateria e todas as propriedades fora do ajuste são idênticos.",flush=True)
    return new,limits

def main():
    if not regular(IMG) or IMG.stat().st_size!=SIZE or digest(IMG)!=IMAGE_SHA:
        raise ValueError("Imagem de origem não confere")
    if not ARCHIVE.is_dir() or ARCHIVE.is_symlink():raise ValueError("Histórico de reversão ausente")
    stem=NAME+"-antes-limites-fabrica"
    keep=ARCHIVE/(stem+".fat.gz")
    meta=ARCHIVE/(stem+".txt")
    if keep.exists() or meta.exists():raise ValueError("Reversão já existe")
    with tempfile.TemporaryDirectory(prefix=".limites-fabrica-",dir=WORK) as tmp:
        tmp=Path(tmp); pre=tmp/"antes";post=tmp/"depois";pre.mkdir();post.mkdir()
        boot=tmp/"boot.fat";backup=tmp/"anterior.fat.gz";candidate=tmp/IMG.name
        with IMG.open("rb") as f:f.seek(OFFSET);original=f.read(LENGTH)
        assert len(original)==LENGTH
        boot.write_bytes(original)
        with gzip.open(backup,"wb",compresslevel=5) as f:f.write(original)
        with gzip.open(backup,"rb") as f:assert hashlib.file_digest(f,"sha256").digest()==hashlib.sha256(original).digest()
        def fat(*args):
            subprocess.run([MCOPY,"-i",boot,*args],check=True,env={**os.environ,"MTOOLSRC":"/dev/null"})
        fat("-s","::/*",str(pre)+"/")
        manifest(pre/"felivium")
        newdtb,limits=patch_dtb((pre/DTB).read_bytes())
        (tmp/DTB).write_bytes(newdtb)
        before=(pre/"boot.ini").read_bytes()
        old=b"max_cpufreq=1512 boot_cpufreq=1296"
        assert before.count(old)==1 and before.count(DTB.encode())==1
        new=before.replace(old,b"max_cpufreq=1296 boot_cpufreq=1296")
        (tmp/"boot.ini").write_bytes(new)
        for name in (DTB,"boot.ini"):fat("-o",str(tmp/name),f"::/{name}")
        fat("-s","::/*",str(post)+"/")
        manifest(post/"felivium")
        a,b=inventory(pre),inventory(post)
        assert {k for k in a.keys()|b.keys() if a.get(k)!=b.get(k)}=={DTB,"boot.ini"}
        assert (post/DTB).read_bytes()==newdtb and (post/"boot.ini").read_bytes()==new
        assert boot.stat().st_size==LENGTH
        print("BOOT verificado: apenas boot.ini e o DTB ativo mudaram.",flush=True)
        subprocess.run(["cp","--preserve=mode","--reflink=auto","--sparse=always","--",IMG,candidate],check=True)
        with candidate.open("r+b") as dst,boot.open("rb") as src:
            dst.seek(OFFSET);shutil.copyfileobj(src,dst);dst.flush();os.fsync(dst.fileno())
        h=hashlib.sha256()
        with IMG.open("rb") as oldimg,candidate.open("rb") as newimg:
            for start,num in ((0,OFFSET),(OFFSET+LENGTH,SIZE-OFFSET-LENGTH)):
                oldimg.seek(start);newimg.seek(start)
                while num:
                    count=min(num,BLOCK); data=newimg.read(count)
                    assert len(data)==count and data==oldimg.read(count),"Região externa ao BOOT diverge"
                    num-=count;h.update(data)
                if start==0:
                    data=newimg.read(LENGTH)
                    assert hashlib.sha256(data).hexdigest()==digest(boot)
                    h.update(data)
        newsha=h.hexdigest()
        assert IMG.stat().st_size==candidate.stat().st_size==SIZE
        assert digest(IMG)==IMAGE_SHA
        info=tmp/meta.name
        info.write_text(f"SHA256 anterior: {IMAGE_SHA}\nSHA256 novo: {newsha}\n"
                        f"BOOT anterior: {keep.name}, offset {OFFSET}, {LENGTH} bytes.\n"
                        "Restaurar em nova cópia da imagem, nunca num cartão.\n")
        sha=tmp/(NAME+".sha256");sha.write_text(f"{newsha}  {IMG.name}\n")
        readme=WORK/(NAME+"-LEIA-ME.txt");note=tmp/readme.name
        note.write_text(readme.read_text().rstrip()+f"\n\nPerfil conservador: CPU 1296 MHz no boot e como teto; GPU {limits[1]/1e6:g} MHz;\n"
                        "teto de tensão da CPU de 1,35 V. Painel, botões e bateria do perfil Felivium\n"
                        "não foram alterados. Testar no R36H com microSD separado após preservar o original.\n")
        for p in (backup,info,sha,note):sync(p)
        for x,y in ((backup,keep),(info,meta),(candidate,IMG),(sha,WORK/sha.name),(note,readme)):os.replace(x,y)
        for loc in (WORK,ARCHIVE):
            fd=os.open(loc,os.O_RDONLY|os.O_DIRECTORY)
            try:os.fsync(fd)
            finally:os.close(fd)
        assert digest(IMG)==newsha
        print(f"{newsha}  {IMG.name}",flush=True)
        print("Região fora do BOOT preservada byte a byte; reversão compacta verificada.",flush=True)

if __name__=="__main__":main()
