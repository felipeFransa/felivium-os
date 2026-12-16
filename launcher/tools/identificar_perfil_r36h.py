#!/usr/bin/env python3
"""Inventário só de leitura de uma pasta BOOT copiada; analisa DTBs, nunca scripts."""
import argparse
import hashlib
import json
import re
import struct
from pathlib import Path


def root_properties(path):
    with path.open("rb") as handle:
        data=handle.read(1024*1024+1)
    if len(data)<40 or len(data)>1024*1024:
        raise ValueError("tamanho fora do limite")
    magic,length,struct_start,strings_start,_,version,_,_,strings_len,struct_len=struct.unpack_from(">10I",data)
    if magic!=0xd00dfeed or version<17 or length>len(data):
        raise ValueError("cabeçalho FDT inválido")
    end=struct_start+struct_len
    str_end=strings_start+strings_len
    if not (40<=struct_start<end<=length and 40<=strings_start<=str_end<=length):
        raise ValueError("offsets FDT inválidos")
    pos=struct_start
    depth=-1
    props={}
    while pos+4<=end:
        tag=struct.unpack_from(">I",data,pos)[0]
        pos+=4
        if tag==1:
            zero=data.find(b"\0",pos,end)
            if zero<0:
                raise ValueError("nome FDT inválido")
            pos=(zero+4)&~3
            depth+=1
        elif tag==2:
            if depth==0:
                return props
            depth-=1
        elif tag==3:
            if pos+8>end:
                raise ValueError("propriedade FDT truncada")
            size,key=struct.unpack_from(">2I",data,pos)
            pos+=8
            label_at=strings_start+key
            zero=data.find(b"\0",label_at,str_end)
            if label_at>=str_end or zero<0 or pos+size>end:
                raise ValueError("propriedade FDT inválida")
            label=data[label_at:zero].decode("ascii",errors="replace")
            if depth==0 and label in {"model","compatible"}:
                values=data[pos:pos+size].decode("utf-8",errors="replace").strip("\0").split("\0")
                props[label]=values[0] if label=="model" and len(values)==1 else values
            pos=(pos+size+3)&~3
        elif tag==4:
            continue
        else:
            raise ValueError("token FDT inválido")
    raise ValueError("raiz FDT incompleta")


def info(folder, profile=False):
    if not folder.is_dir():
        raise ValueError(f"pasta inexistente: {folder}")
    dtbs=[]
    for path in sorted(folder.glob("*.dtb")):
        if not path.is_file() or path.is_symlink():
            continue
        try:
            props=root_properties(path)
            sha=hashlib.sha256(path.read_bytes()).hexdigest()
            dtbs.append({"arquivo":path.name,"sha256":sha,**props})
        except (OSError,ValueError) as err:
            dtbs.append({"arquivo":path.name,"erro":str(err)})
    conf=folder/"boot.ini"
    refs=[]
    if conf.is_file() and not conf.is_symlink():
        with conf.open("rb") as f:
            text=f.read(128*1024).decode(errors="replace")
        refs=list(dict.fromkeys(re.findall(r"(?<!\w)[\w.-]+\.dtb\b",text,re.I)))
    for entry in dtbs:
        entry["citado_no_boot_ini"]=entry["arquivo"] in refs
    return {"perfil":folder.name if profile else None, "referencias_boot_ini":refs,"dtbs":dtbs}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--referencia",type=Path,required=True,help="Pasta boot/ copiada da imagem ou checkout dArkOSen")
    p.add_argument("--boot-original",type=Path,help="Pasta BOOT do backup, não o cartão")
    args=p.parse_args()
    ref=args.referencia.resolve()
    names=sorted(d for d in (ref/"dtb/r36s").glob("*") if d.is_dir() and not d.is_symlink() and
                 re.search(r"r36h[- _]*pro[- _]*max",d.name,re.I))
    result={"perfis_r36h_pro_max":[info(d,True) for d in names],
            "nota":"Mesmo nome de produto, model genérico do DTB e resolução não provam revisão da placa."}
    if args.boot_original:
        try:
            stock=info(args.boot_original.resolve())
        except ValueError as exc:
            p.error(str(exc))
        sha_set={x["sha256"] for x in stock["dtbs"] if "sha256" in x}
        for candidate in result["perfis_r36h_pro_max"]:
            candidate["arquivos_com_hash_igual"]=[d["arquivo"] for d in candidate["dtbs"] if d.get("sha256") in sha_set]
        result["boot_original"]=stock
        result["nota"]+=" Um hash diferente é inconclusivo: os DTBs dArkOSen são modificados."
    print(json.dumps(result,ensure_ascii=False,indent=2))


if __name__=="__main__":
    main()
