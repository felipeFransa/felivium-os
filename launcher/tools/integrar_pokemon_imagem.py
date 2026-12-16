#!/usr/bin/env python3
"""Substitui somente o payload Felivium na imagem de teste escolhida.
Não aceita dispositivos. Preserva o BOOT anterior para rollback verificável."""
import gzip
import hashlib
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "arm64-work"
NAME = "Felivium-OS-0.0.1-Teste"
IMG = WORK / (NAME + ".img")
KNOWN = "98fdf1067475adb29a5fa5f6932306fc24544c078e4a186a088892d18d6699bc"
PAYLOAD = WORK / "Felivium-Pokemon-Teste/BOOT/felivium"
MCOPY = WORK / "boot-direto-tools/usr/bin/mcopy"
ARCHIVE = WORK / "historico-boot-compactado"
OFFSET, LENGTH, SIZE = 16777216, 104857600, 7930380288
FILES = {"FELIVIUM.ELF", "RETROARCH.ELF", "SHA256SUMS"}
BLOCK = 8 * 1024 * 1024

def regular(path):
    return stat.S_ISREG(path.lstat().st_mode)

def digest(path):
    with path.open("rb") as fp:
        return hashlib.file_digest(fp, "sha256").hexdigest()

def sync(path):
    with path.open("rb") as file:
        os.fsync(file.fileno())

def inventory(root):
    return {p.relative_to(root).as_posix():digest(p) for p in root.rglob("*") if p.is_file()}

def manifest(folder):
    manifest = folder / "SHA256SUMS"
    for row in manifest.read_text().splitlines():
        h,sep,name=row.partition("  ")
        if not sep or not re.fullmatch("[a-f0-9]{64}",h) or not re.fullmatch("[A-Za-z0-9_.-]+",name):
            raise ValueError("manifesto não esperado")
        if not regular(folder/name) or digest(folder/name)!=h:
            raise ValueError("arquivo inválido no manifesto: " + name)

def main():
    if not regular(IMG) or IMG.stat().st_size != SIZE or digest(IMG) != KNOWN:
        raise ValueError("a imagem escolhida não é a versão de origem esperada")
    for basename in FILES:
        if not regular(PAYLOAD/basename):
            raise ValueError("arquivo candidato inválido: " + basename)
    for basename in FILES - {"SHA256SUMS"}:
        binary=PAYLOAD/basename
        hdr=subprocess.check_output(["readelf","-h",binary],text=True)
        if not re.search(r"Machine:\s+AArch64",hdr): raise ValueError("ELF não é ARM64")
    if not ARCHIVE.is_dir() or ARCHIVE.is_symlink():
        raise ValueError("arquivo de histórico indisponível")
    with tempfile.TemporaryDirectory(prefix=".integrar-pokemon-",dir=WORK) as tmp:
        tmp=Path(tmp); boot=tmp/"boot.fat"; candidate=tmp/IMG.name
        bkp=tmp/"boot-anterior.fat.gz"
        pre,post=tmp/"antes",tmp/"depois"
        pre.mkdir(); post.mkdir()
        with IMG.open("rb") as fp:
            fp.seek(OFFSET)
            original=fp.read(LENGTH)
        if len(original)!=LENGTH:
            raise ValueError("BOOT truncado")
        boot.write_bytes(original)
        with gzip.open(bkp,"wb",compresslevel=5) as fp:
            fp.write(original)
        with gzip.open(bkp,"rb") as fp:
            if hashlib.file_digest(fp,"sha256").digest()!=hashlib.sha256(original).digest():
                raise ValueError("backup da partição BOOT não verificou")
        def fat(*args):
            subprocess.run([MCOPY,"-i",boot,*args],check=True,env={**os.environ,"MTOOLSRC":"/dev/null"})
        fat("-s","::/*",str(pre)+"/")
        manifest(pre/"felivium")
        for name in sorted(FILES):
            fat("-o",str(PAYLOAD/name),f"::/felivium/{name}")
        fat("-s","::/*",str(post)+"/")
        manifest(post/"felivium")
        before,after=inventory(pre),inventory(post)
        changed={p for p in set(before)|set(after) if before.get(p)!=after.get(p)}
        if changed != {f"felivium/{n}" for n in FILES}:
            raise ValueError(f"mudanças inesperadas na partição BOOT: {changed}")
        for n in FILES:
            if after[f"felivium/{n}"] != digest(PAYLOAD/n):
                raise ValueError(f"payload diferente ao extrair {n}")
        for rel in ("firstboot.sh","felivium/iniciar.sh"):
            subprocess.run(["bash","-n",post/rel],check=True)
        if boot.stat().st_size!=LENGTH:
            raise ValueError("tamanho de BOOT alterado")
        subprocess.run(["cp","--preserve=mode","--reflink=auto","--sparse=always","--",IMG,candidate],check=True)
        with candidate.open("r+b") as dst, boot.open("rb") as fp:
            dst.seek(OFFSET)
            shutil.copyfileobj(fp,dst)
            dst.flush();os.fsync(dst.fileno())
        candidate_hash=hashlib.sha256()
        with IMG.open("rb") as old, candidate.open("rb") as new:
            for start,size in ((0,OFFSET),(OFFSET+LENGTH,SIZE-OFFSET-LENGTH)):
                old.seek(start);new.seek(start)
                while size:
                    count=min(size,BLOCK)
                    data=new.read(count)
                    if len(data)!=count or data!=old.read(count):
                        raise ValueError("houve alteração fora de BOOT")
                    candidate_hash.update(data)
                    size-=count
                if start==0:
                    data=new.read(LENGTH)
                    if hashlib.sha256(data).hexdigest()!=digest(boot):
                        raise ValueError("BOOT final difere do BOOT validado")
                    candidate_hash.update(data)
        newhash=candidate_hash.hexdigest()
        if candidate.stat().st_size!=SIZE or newhash==KNOWN:
            raise ValueError("imagem candidata inválida")
        stem=NAME+"-antes-pokemon"
        preserved=ARCHIVE/(stem+".fat.gz")
        recovery=tmp/(stem+".txt")
        recovery.write_text(f"{IMG.name}\nSHA256 antes: {KNOWN}\nSHA256 depois: {newhash}\n"
                           f"BOOT anterior comprimido: {preserved.name}\n"
                           f"Offset: {OFFSET} bytes; comprimento: {LENGTH} bytes.\n"
                           "Para recuperar, restaurar BOOT em uma nova cópia da imagem, nunca em um cartão.\n")
        sha=tmp/(NAME+".sha256")
        sha.write_text(f"{newhash}  {IMG.name}\n")
        readme=WORK/(NAME+"-LEIA-ME.txt")
        note=tmp/readme.name
        doc=readme.read_text().replace("Use a imagem de mesmo nome (.img). A versão anterior continua disponível.",
                                      "Use apenas a imagem de mesmo nome (.img) com o SHA256 atualizado.")
        note.write_text(doc.rstrip()+"\n\nPokémon FireRed e LeafGreen PT-BR: seis troféus offline em cada versão.\n"
                        "Não há ROMs na imagem. Importe as ROMs compatíveis após a expansão.\n"
                        "Abra o jogo com mGBA, receba o inicial e confira o aviso; saia para\n"
                        "Aplicativos > Conquistas. Use esquerda/direita para alternar os jogos.\n"
                        "Carregar um estado mais antigo não apaga os troféus já ganhos.\n"
                        "Troféus testados em estados simulados; confirmação no R36H pendente.\n")
        for file in (bkp,recovery,sha,note): sync(file)
        if preserved.exists() or (ARCHIVE/recovery.name).exists():
            raise ValueError("arquivo de recuperação já existe")
        os.replace(bkp,preserved)
        os.replace(recovery,ARCHIVE/recovery.name)
        os.replace(candidate,IMG)
        os.replace(sha,WORK/sha.name)
        os.replace(note,readme)
        # Verificação independente do arquivo já publicado no caminho definitivo.
        if digest(IMG)!=newhash:
            raise ValueError("arquivo final não confere")
        print(f"{newhash}  {IMG.name}")
        for p in sorted(changed): print("Alterado:",p)
        print("Fora da partição BOOT: idêntico byte a byte")
        print("Reversão compactada:",preserved.name,preserved.stat().st_size,"bytes")
if __name__=="__main__":
    main()
