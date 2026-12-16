#!/usr/bin/env python3
"""Integra os frontends de pausa à imagem de teste verificada. Nunca abre cartão/dispositivo."""
import gzip
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from integrar_pokemon_imagem import (
    ARCHIVE, BLOCK, IMG, LENGTH, MCOPY, NAME, OFFSET, SIZE, WORK,
    digest, inventory, manifest, regular, sync,
)

EXPECTED = "c7ec612ad6896ae56eba4eeaf143694288b3ae606e141c5eb41c657ea00b5152"
STAGE = WORK / "Felivium-Menus-Teste"
SOURCES = {
    "FELIVIUM.ELF": (STAGE / "ports/felivium/felivium-launcher", "AArch64"),
    "RETROARCH.ELF": (WORK / "retroarch-native-build/codigo/retroarch", "AArch64"),
    "RETRO32.ELF": (WORK / "felivium-interface-ps1/retroarch-felivium-armhf", "ARM"),
}
DISK_NAMES = {"RETRO32.ELF": "RETRO32.GZ"}
OLD_GUARD = '{ [ ! -f "$felivium_stage/RETROARCH.ELF" ] || [ -x /opt/felivium/retroarch-felivium ]; }; then exit 0; fi'
NEW_GUARD = '{ [ ! -f "$felivium_stage/RETROARCH.ELF" ] || [ -x /opt/felivium/retroarch-felivium ]; } && \\\n       { [ ! -f "$felivium_stage/RETRO32.GZ" ] || [ -x /opt/felivium/retroarch32-felivium ]; }; then exit 0; fi'
ANCHOR='    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new'
EXTRA='''    if [ -f RETRO32.GZ ]; then
        gzip -dc -- RETRO32.GZ > /opt/felivium/retroarch32-felivium.new
        chmod 0755 /opt/felivium/retroarch32-felivium.new
        mv -f /opt/felivium/retroarch32-felivium.new /opt/felivium/retroarch32-felivium
    fi
'''

def check_elf(path, machine):
    if not regular(path): raise ValueError(f"binário ausente: {path.name}")
    out=subprocess.check_output(["readelf","-h","-l",path],text=True)
    if not re.search(rf"Machine:\s+{machine}\s*$",out,re.M):
        raise ValueError(f"arquitetura diferente de {machine}: {path.name}")
    ld="ld-linux-armhf.so.3" if machine=="ARM" else "ld-linux-aarch64.so.1"
    if f"/lib/{ld}" not in out: raise ValueError(f"carregador divergente: {path.name}")
    if machine=="ARM" and "hard-float ABI" not in out:
        raise ValueError("RetroArch de PS1 não é ARMHF")

def main():
    if not regular(IMG) or IMG.stat().st_size!=SIZE or digest(IMG)!=EXPECTED:
        raise ValueError("A imagem ativa não é a 0.0.1 verificada com os troféus")
    for path, machine in SOURCES.values(): check_elf(path,machine)
    if not ARCHIVE.is_dir() or ARCHIVE.is_symlink(): raise ValueError("histórico indisponível")
    with tempfile.TemporaryDirectory(prefix=".integrar-menus-",dir=WORK) as tmp:
        tmp=Path(tmp); boot=tmp/"boot.fat"; candidate=tmp/IMG.name
        old_boot=tmp/"boot-anterior.fat.gz"
        pre,post,stage=(tmp/x for x in ("antes","depois","payload"))
        for p in (pre,post,stage):p.mkdir()
        with IMG.open("rb") as f:
            f.seek(OFFSET); original=f.read(LENGTH)
        if len(original)!=LENGTH: raise ValueError("BOOT truncado")
        boot.write_bytes(original)
        with gzip.open(old_boot,"wb",compresslevel=5) as f: f.write(original)
        with gzip.open(old_boot,"rb") as f:
            if hashlib.file_digest(f,"sha256").digest()!=hashlib.sha256(original).digest():
                raise ValueError("BOOT anterior não conferiu")
        def fat(*args):
            subprocess.run([MCOPY,"-i",boot,*args],check=True,env={**os.environ,"MTOOLSRC":"/dev/null"})
        fat("-s","::/*",str(pre)+"/")
        manifest(pre/"felivium")
        for f in (pre/"felivium").iterdir():
            if f.is_file(): shutil.copyfile(f,stage/f.name)
        for name,(src,_) in SOURCES.items():
            if name in DISK_NAMES:
                with src.open("rb") as raw, (stage/DISK_NAMES[name]).open("wb") as out:
                    with gzip.GzipFile(filename="", fileobj=out, mode="wb", mtime=0) as packed:
                        shutil.copyfileobj(raw,packed)
            else:
                shutil.copyfile(src,stage/name)
        mf=stage/"SHA256SUMS"
        mf.write_text("".join(f"{digest(f)}  {f.name}\n" for f in sorted(stage.iterdir()) if f.name!="SHA256SUMS"))
        manifest(stage)
        files={DISK_NAMES.get(n,n) for n in SOURCES}|{"SHA256SUMS"}
        for f in sorted(stage.iterdir()):
            if f.name in files: fat("-o",str(f),f"::/felivium/{f.name}")
        script=(pre/"firstboot.sh").read_text()
        if script.count(OLD_GUARD)!=1 or script.count(ANCHOR)!=1:
            raise ValueError("firstboot divergente do perfil aprovado")
        hook=tmp/"firstboot.sh"
        hook.write_text(script.replace(OLD_GUARD,NEW_GUARD).replace(ANCHOR,EXTRA+ANCHOR))
        for f in (hook,stage/"iniciar.sh"): subprocess.run(["bash","-n",f],check=True)
        fat("-o",str(hook),"::/firstboot.sh")
        fat("-s","::/*",str(post)+"/")
        manifest(post/"felivium")
        before,after=inventory(pre),inventory(post)
        changed={p for p in set(before)|set(after) if before.get(p)!=after.get(p)}
        allowed={f"felivium/{n}" for n in files}|{"firstboot.sh"}
        if changed!=allowed:
            raise ValueError(f"mudanças fora do pacote esperado: {sorted(changed)}")
        for name,(path,machine) in SOURCES.items():
            placed=post/"felivium"/DISK_NAMES.get(name,name)
            if placed.suffix==".GZ":
                with gzip.open(placed,"rb") as stream:
                    extracted_hash=hashlib.file_digest(stream,"sha256").hexdigest()
            else:
                extracted_hash=digest(placed)
                check_elf(placed,machine)
            if extracted_hash!=digest(path):raise ValueError(f"binário extraído difere: {name}")
        if boot.stat().st_size!=LENGTH:raise ValueError("tamanho da partição mudou")
        # Exercise the installed hook in a disposable pseudo-root; never start
        # the stock expansion script or interact with a real system directory.
        fake=tmp/"pseudo"
        fake.mkdir()
        shutil.copytree(post,fake/"boot")
        qa=tmp/"test-firstboot.sh"
        text=hook.read_text()
        expansion="/boot/expandtoexfat.sh > /dev/tty1 2>&1"
        if text.count(expansion)!=1:
            raise ValueError("comando de expansão inesperado")
        text=text.replace(expansion,": # expansão de verdade não é executada no teste")
        for directory in ("/boot","/opt/felivium","/etc/systemd/system/emulationstation.service.d"):
            text=text.replace(directory,str(fake)+directory)
        qa.write_text(text)
        marker=fake/"boot/FELIVIUM-STOCK"
        marker.touch()
        subprocess.run(["bash",qa],check=True,cwd=fake)
        if (fake/"opt/felivium").exists():
            raise ValueError("modo de recuperação não impediu a instalação")
        marker.unlink()
        subprocess.run(["bash",qa],check=True,cwd=fake)
        for source,target in (("FELIVIUM.ELF","felivium-launcher"),
                              ("RETROARCH.ELF","retroarch-felivium"),
                              ("RETRO32.ELF","retroarch32-felivium")):
            installed=fake/"opt/felivium"/target
            if not os.access(installed,os.X_OK) or digest(installed)!=digest(SOURCES[source][0]):
                raise ValueError("instalação inicial não reproduziu o payload")
        if not (fake/"etc/systemd/system/emulationstation.service.d/90-felivium.conf").is_file():
            raise ValueError("instalação inicial não instalou o serviço")
        print("BOOT, manifesto, três executáveis e recuperação validados em cópia",flush=True)
        subprocess.run(["cp","--preserve=mode","--reflink=auto","--sparse=always","--",IMG,candidate],check=True)
        with candidate.open("r+b") as dst, boot.open("rb") as src:
            dst.seek(OFFSET);shutil.copyfileobj(src,dst);dst.flush();os.fsync(dst.fileno())
        hasher=hashlib.sha256()
        with IMG.open("rb") as old,candidate.open("rb") as new:
            for start,size in ((0,OFFSET),(OFFSET+LENGTH,SIZE-OFFSET-LENGTH)):
                old.seek(start);new.seek(start)
                while size:
                    n=min(BLOCK,size);data=new.read(n)
                    if len(data)!=n or data!=old.read(n):raise ValueError("alteração fora de BOOT")
                    hasher.update(data);size-=n
                if start==0:
                    data=new.read(LENGTH)
                    if hashlib.sha256(data).hexdigest()!=digest(boot):raise ValueError("BOOT final divergiu")
                    hasher.update(data)
        newsha=hasher.hexdigest()
        if candidate.stat().st_size!=SIZE:raise ValueError("tamanho da imagem final divergente")
        rb=ARCHIVE/(NAME+"-antes-menus.fat.gz")
        rbtxt=ARCHIVE/(NAME+"-antes-menus.txt")
        if rb.exists() or rbtxt.exists():raise ValueError("já existe rollback para esta etapa")
        recover=tmp/rbtxt.name
        recover.write_text(f"Imagem: {IMG.name}\nSHA256 anterior: {EXPECTED}\nSHA256 depois: {newsha}\n"
                           f"Offset BOOT: {OFFSET}\nTamanho BOOT: {LENGTH}\nBOOT anterior: {rb.name}\n"
                           "Restaurar unicamente em cópia de arquivo, jamais em dispositivo.\n")
        check=tmp/(NAME+".sha256")
        check.write_text(f"{newsha}  {IMG.name}\n")
        note=WORK/(NAME+"-LEIA-ME.txt")
        note_new=tmp/note.name
        note_new.write_text(note.read_text().rstrip()+"\n\nPausa Felivium: GBA/mGBA, GB e GBC/Gambatte, NES/Nestopia,\n"
                            "SNES/Snes9x e PS1/PCSX-ReARMed Rumble. Start + Select abre a pausa\n"
                            "e B volta ao jogo. PS1 mantém Controle de discos quando suportado.\n"
                            "Os núcleos, saves, biblioteca e perfis de execução de cada plataforma\n"
                            "foram preservados; o menu é aplicado por um perfil temporário.\n"
                            "A opção de recuperação FELIVIUM-STOCK-RA mantém o frontend original.\n"
                            "Revisão de placa, boot, controle e vídeo físico seguem a validar.\n")
        for f in (old_boot,recover,check,note_new):sync(f)
        os.replace(old_boot,rb)
        os.replace(recover,rbtxt)
        os.replace(candidate,IMG)
        os.replace(check,WORK/check.name)
        os.replace(note_new,note)
        if digest(IMG)!=newsha:raise ValueError("checksum da imagem após publicar não confere")
        print(f"{newsha}  {IMG.name}",flush=True)
        print("Fora da partição BOOT: sem mudanças, confirmado byte a byte.")
        print("Arquivos alterados:",", ".join(sorted(changed)))
        print("Reversão compactada:",rb.name)

if __name__=="__main__":main()
