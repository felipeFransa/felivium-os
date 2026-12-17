#!/usr/bin/env python3
"""Substitui só o launcher da imagem local cuja pausa já foi validada."""
import gzip
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from integrar_pokemon_imagem import (
    ARCHIVE, BLOCK, IMG, LENGTH, MCOPY, NAME, OFFSET, SIZE, WORK,
    digest, inventory, manifest, regular, sync,
)
from verificar_elf_felivium import check_elf

EXPECTED = "43e3bb99411b850d51d65a24ebb75099a5c946c510a6231ffae0b6c60fb573bf"
LAUNCHER = WORK/"Felivium-Captura-Teste/ports/felivium/felivium-launcher"

def main():
    if not regular(IMG) or IMG.stat().st_size != SIZE or digest(IMG) != EXPECTED:
        raise ValueError("Imagem base não é a edição de menus já verificada")
    check_elf(LAUNCHER,"AArch64")
    if not ARCHIVE.is_dir() or ARCHIVE.is_symlink(): raise ValueError("Histórico indisponível")
    with tempfile.TemporaryDirectory(prefix=".integrar-capturas-",dir=WORK) as tmp:
        tmp=Path(tmp); boot=tmp/"boot.fat"; candidate=tmp/IMG.name
        pre,post=(tmp/x for x in ("antes","depois"))
        pre.mkdir();post.mkdir()
        with IMG.open("rb") as f:
            f.seek(OFFSET);original=f.read(LENGTH)
        if len(original)!=LENGTH:raise ValueError("BOOT truncado")
        boot.write_bytes(original)
        preserved=tmp/"anterior.fat.gz"
        with gzip.open(preserved,"wb",compresslevel=5) as f: f.write(original)
        with gzip.open(preserved,"rb") as f:
            if hashlib.file_digest(f,"sha256").digest()!=hashlib.sha256(original).digest():
                raise ValueError("Backup anterior não confere")
        def fat(*args):
            subprocess.run([MCOPY,"-i",boot,*args],check=True,env={**os.environ,"MTOOLSRC":"/dev/null"})
        fat("-s","::/*",str(pre)+"/")
        manifest(pre/"felivium")
        sums=tmp/"SHA256SUMS"
        rows=(pre/"felivium/SHA256SUMS").read_text().splitlines()
        if sum(line.endswith("  FELIVIUM.ELF") for line in rows)!=1:
            raise ValueError("Manifesto base não tem uma única entrada de launcher")
        sums.write_text("".join((digest(LAUNCHER)+"  FELIVIUM.ELF" if row.endswith("  FELIVIUM.ELF") else row)+"\n" for row in rows))
        fat("-o",str(LAUNCHER),"::/felivium/FELIVIUM.ELF")
        fat("-o",str(sums),"::/felivium/SHA256SUMS")
        fat("-s","::/*",str(post)+"/")
        manifest(post/"felivium")
        a,b=inventory(pre),inventory(post)
        changes={k for k in set(a)|set(b) if a.get(k)!=b.get(k)}
        if changes!={"felivium/FELIVIUM.ELF","felivium/SHA256SUMS"}:
            raise ValueError(f"Mudanças fora do escopo: {changes}")
        if boot.stat().st_size!=LENGTH or b["felivium/FELIVIUM.ELF"]!=digest(LAUNCHER):
            raise ValueError("Falha conferindo BOOT ou launcher")
        print("BOOT confirmado: launcher novo; emuladores, expansão, mídia e troféus intactos.",flush=True)
        subprocess.run(["cp","--preserve=mode","--reflink=auto","--sparse=always","--",IMG,candidate],check=True)
        with candidate.open("r+b") as dst,boot.open("rb") as src:
            dst.seek(OFFSET); shutil.copyfileobj(src,dst); dst.flush();os.fsync(dst.fileno())
        h=hashlib.sha256()
        with IMG.open("rb") as old,candidate.open("rb") as new:
            for start,size in ((0,OFFSET),(OFFSET+LENGTH,SIZE-OFFSET-LENGTH)):
                old.seek(start);new.seek(start)
                while size:
                    n=min(size,BLOCK);d=new.read(n)
                    if len(d)!=n or d!=old.read(n):raise ValueError("Região fora de BOOT mudou")
                    h.update(d);size-=n
                if start==0:
                    d=new.read(LENGTH)
                    if hashlib.sha256(d).hexdigest()!=digest(boot):raise ValueError("BOOT divergiu")
                    h.update(d)
        newsha=h.hexdigest()
        if candidate.stat().st_size!=SIZE:raise ValueError("Imagem candidata com tamanho diferente")
        filename=NAME+"-antes-capturas"
        rb=ARCHIVE/(filename+".fat.gz")
        metadata=ARCHIVE/(filename+".txt")
        if rb.exists() or metadata.exists():raise ValueError("Já existe versão de reversão")
        restore=tmp/metadata.name
        restore.write_text(f"SHA256 anterior: {EXPECTED}\nSHA256 novo: {newsha}\n"
                           f"BOOT anterior: {rb.name}, offset {OFFSET}, tamanho {LENGTH}.\n"
                           "Restaurar em cópia do arquivo da imagem, nunca no cartão.\n")
        side=tmp/(NAME+".sha256")
        side.write_text(f"{newsha}  {IMG.name}\n")
        guide=WORK/(NAME+"-LEIA-ME.txt")
        updated=tmp/guide.name
        updated.write_text(guide.read_text().rstrip()+"\n\nCapturar tela: no menu de pausa das seis plataformas do teste,\n"
                           "logo acima de Sair. PNG do jogo, com a marca Felivium,\n"
                           "sem o menu desenhado por cima. Confira em Aplicativos > Galeria.\n"
                           "A captura limpa requer o framebuffer de software do núcleo;\n"
                           "se ele não estiver disponível, o jogo informa que não capturou.\n")
        for f in (preserved,restore,side,updated):sync(f)
        os.replace(preserved,rb)
        os.replace(restore,metadata)
        os.replace(candidate,IMG)
        os.replace(side,WORK/side.name)
        os.replace(updated,guide)
        if digest(IMG)!=newsha:raise ValueError("SHA256 da imagem publicada divergiu")
        print(f"{newsha}  {IMG.name}",flush=True)

if __name__=="__main__":main()
