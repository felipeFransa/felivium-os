#!/usr/bin/env python3
"""Adiciona textos de ligar/desligar na imagem de teste, sem montar ou gravar mídia."""
import gzip
import hashlib
import os
from pathlib import Path
import pty
import select
import shutil
import subprocess
import tempfile
import time

from integrar_pokemon_imagem import (
    ARCHIVE, BLOCK, IMG, LENGTH, MCOPY, NAME, OFFSET, SIZE, WORK,
    digest, inventory, manifest, regular, sync,
)

EXPECTED = "c98e0a57fd4c2069361af6a11050896c9d01ba0138415be1fb028b87ab421fcd"
STOCK_FINISH = "b72ef09a8a28db2ae3b472a8bb6bb3e1e17cbe209cd117716e54f210065b7ac2"

SOURCE = Path(__file__).resolve().parents[1]/"assets/boot/felivium-texto-console.sh"
ASSET = "FELIVTXT.SH"
GUARD = '       [ -f /etc/systemd/system/emulationstation.service.d/90-felivium.conf ] &&'
ANCHOR = '    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new'
EXPANSION = '/boot/expandtoexfat.sh > /dev/tty1 2>&1'
INSTALL = r'''    # Textos de boas-vindas e despedida. Sem mudar o fluxo de energia,
    # o serviço original ou o título dArkOSen usado pelo ThemeMaster.
    if [ -f FELIVTXT.SH ]; then
        install -d -m 0755 /usr/lib/systemd/system-shutdown
        if [ -f /usr/local/bin/boot_text.sh ] && [ ! -e /usr/local/bin/boot_text.sh.felivium-original ]; then
            cp -p /usr/local/bin/boot_text.sh /usr/local/bin/boot_text.sh.felivium-original
        fi
        install -m 0755 FELIVTXT.SH /usr/local/bin/boot_text.sh.felivium-new
        mv -f /usr/local/bin/boot_text.sh.felivium-new /usr/local/bin/boot_text.sh
        install -m 0755 FELIVTXT.SH /usr/lib/systemd/system-shutdown/felivium-text.felivium-new
        mv -f /usr/lib/systemd/system-shutdown/felivium-text.felivium-new /usr/lib/systemd/system-shutdown/felivium-text
        # No perfil de fábrica conhecido, evitar a velha mensagem duplicada.
        # Se o script divergir, preservá-lo integralmente.
        if printf '%s  %s
' '__FINISH_HASH__' /usr/local/bin/finish.sh | sha256sum --quiet -c - 2>/dev/null; then
            cp -p /usr/local/bin/finish.sh /usr/local/bin/finish.sh.felivium-original
            sed '/GOODBYE!/d' /usr/local/bin/finish.sh > /usr/local/bin/finish.sh.felivium-new
            bash -n /usr/local/bin/finish.sh.felivium-new
            chmod --reference=/usr/local/bin/finish.sh /usr/local/bin/finish.sh.felivium-new
            mv -f /usr/local/bin/finish.sh.felivium-new /usr/local/bin/finish.sh
        fi
    fi
'''.replace("__FINISH_HASH__",STOCK_FINISH)

def test_tty(path, mode, wanted):
    master,slave=pty.openpty()
    check=path.parent/f"dummy-tty-{mode}.sh"
    text=path.read_text()
    assert text.count("/dev/tty1")==1
    check.write_text(text.replace("/dev/tty1",os.ttyname(slave)))
    try:
        p=subprocess.run(["sh",check,mode],timeout=3,capture_output=True)
        assert p.returncode==0,p.stderr
        captures=b""
        end=time.monotonic()+0.25
        while time.monotonic()<end and select.select([master],[],[],0.025)[0]:
            captures+=os.read(master,4096)
        if wanted is None: assert not captures,captures
        else: assert wanted.encode() in captures,captures
    finally:
        os.close(master); os.close(slave)

def test_installer(tmp, after, hook, stock_fixture):
    fake=tmp/"raiz-teste"
    shutil.copytree(after,fake/"boot")
    local=fake/"usr/local/bin"; local.mkdir(parents=True)
    shutdown=fake/"usr/lib/systemd/system-shutdown"
    for basename in ("boot_text.sh","finish.sh"):
        shutil.copyfile(stock_fixture/basename,local/basename)
        (local/basename).chmod(0o755)
    body=hook.read_text()
    assert body.count(EXPANSION)==1
    body=body.replace(EXPANSION,": # a expansão real não roda na simulação")
    for absolute in ("/boot/","/opt/felivium","/etc/systemd/","/usr/local/bin/","/usr/lib/systemd/"):
        body=body.replace(absolute,str(fake)+absolute)
    test=tmp/"firstboot-isolado.sh"
    test.write_text(body)
    recovery=fake/"boot/FELIVIUM-STOCK"
    recovery.touch()
    subprocess.run(["bash",test],check=True,cwd=fake)
    assert not shutdown.exists()
    assert digest(local/"finish.sh")==STOCK_FINISH
    recovery.unlink()
    subprocess.run(["bash",test],check=True,cwd=fake)
    assert digest(local/"boot_text.sh")==digest(SOURCE)
    for basename in ("boot_text.sh","finish.sh"):
        assert digest(local/(basename+".felivium-original"))==digest(stock_fixture/basename)
    assert digest(shutdown/"felivium-text")==digest(SOURCE)
    assert os.access(shutdown/"felivium-text",os.X_OK)
    assert (local/"finish.sh").read_text().splitlines()==[
        line for line in (stock_fixture/"finish.sh").read_text().splitlines()
        if "GOODBYE!" not in line
    ]
    assert (fake/"etc/systemd/system/emulationstation.service.d/90-felivium.conf").is_file()
    test_tty(local/"boot_text.sh","boot","Bem vindo Felivium OS")
    test_tty(shutdown/"felivium-text","poweroff","Adeus, Felivium OS")
    test_tty(shutdown/"felivium-text","reboot",None)
    subprocess.run(["bash",test],check=True,cwd=fake)
    assert digest(local/"boot_text.sh")==digest(SOURCE)

def main():
    if not regular(IMG) or IMG.stat().st_size!=SIZE or digest(IMG)!=EXPECTED:
        raise ValueError("Não é a imagem verificada após incluir as capturas")
    if not ARCHIVE.is_dir() or ARCHIVE.is_symlink():raise ValueError("Histórico ausente")
    if not regular(SOURCE):raise ValueError("Script de texto não encontrado")
    subprocess.run(["sh","-n",SOURCE],check=True)
    with tempfile.TemporaryDirectory(prefix=".integrar-textos-",dir=WORK) as tmp:
        tmp=Path(tmp); boot=tmp/"boot.fat"; candidate=tmp/IMG.name
        pre,post=tmp/"antes",tmp/"depois"
        pre.mkdir();post.mkdir()
        archive=tmp/"boot-anterior.fat.gz"
        with IMG.open("rb") as f:
            f.seek(OFFSET);original=f.read(LENGTH)
        if len(original)!=LENGTH:raise ValueError("BOOT truncado")
        boot.write_bytes(original)
        with gzip.open(archive,"wb",compresslevel=5) as f:f.write(original)
        with gzip.open(archive,"rb") as f:
            if hashlib.file_digest(f,"sha256").digest()!=hashlib.sha256(original).digest():
                raise ValueError("Cópia do BOOT divergiu")
        def fat(*args):
            subprocess.run([MCOPY,"-i",boot,*args],check=True,env={**os.environ,"MTOOLSRC":"/dev/null"})
        fat("-s","::/*",str(pre)+"/")
        manifest(pre/"felivium")
        old=(pre/"firstboot.sh").read_text()
        if old.count(GUARD)!=1 or old.count(ANCHOR)!=1:
            raise ValueError("hook de origem diverge")
        gate='       [ -x /usr/lib/systemd/system-shutdown/felivium-text ] &&'
        hook=tmp/"firstboot.sh"
        hook.write_text(old.replace(GUARD, GUARD+"\n"+gate).replace(ANCHOR,INSTALL+ANCHOR))
        subprocess.run(["bash","-n",hook],check=True)
        sums=tmp/"SHA256SUMS"
        sums.write_bytes((pre/"felivium/SHA256SUMS").read_bytes()+(digest(SOURCE)+"  "+ASSET+"\n").encode())
        fat("-o",str(SOURCE),f"::/felivium/{ASSET}")
        fat("-o",str(sums),"::/felivium/SHA256SUMS")
        fat("-o",str(hook),"::/firstboot.sh")
        fat("-s","::/*",str(post)+"/")
        manifest(post/"felivium")
        a,b=inventory(pre),inventory(post)
        changed={k for k in set(a)|set(b) if a.get(k)!=b.get(k)}
        if changed!={"firstboot.sh",f"felivium/{ASSET}","felivium/SHA256SUMS"}:
            raise ValueError(f"Arquivos alterados fora do escopo: {changed}")
        if boot.stat().st_size!=LENGTH or b[f"felivium/{ASSET}"]!=digest(SOURCE):
            raise ValueError("Novo BOOT diverge")
        fixture=tmp/"base-local"
        fixture.mkdir()
        bt=WORK/"btrfs-tools/tool/usr/bin/btrfs"
        part=WORK/"darkosen-11112026/rootfs-somente-leitura.btrfs"
        selected=r"^/(|usr(|/local(|/bin(|/boot_text.sh|/finish.sh))))$"
        subprocess.run([bt,"restore","-i","-S","--path-regex",selected,part,fixture],check=True)
        stock_fixture=fixture/"usr/local/bin"
        if digest(stock_fixture/"finish.sh")!=STOCK_FINISH:
            raise ValueError("Script original de despedida não confere")
        test_installer(tmp,post,hook,stock_fixture)
        print("Boot e desligamento simulados em terminal isolado: mensagens exatas; recuperação preservada.",flush=True)
        subprocess.run(["cp","--preserve=mode","--reflink=auto","--sparse=always","--",IMG,candidate],check=True)
        with candidate.open("r+b") as dst,boot.open("rb") as src:
            dst.seek(OFFSET);shutil.copyfileobj(src,dst);dst.flush();os.fsync(dst.fileno())
        h=hashlib.sha256()
        with IMG.open("rb") as old,candidate.open("rb") as new:
            for start,size in ((0,OFFSET),(OFFSET+LENGTH,SIZE-OFFSET-LENGTH)):
                old.seek(start);new.seek(start)
                while size:
                    n=min(size,BLOCK);data=new.read(n)
                    if len(data)!=n or data!=old.read(n):raise ValueError("Região fora de BOOT mudou")
                    h.update(data);size-=n
                if start==0:
                    data=new.read(LENGTH)
                    if hashlib.sha256(data).hexdigest()!=digest(boot):raise ValueError("BOOT final diverge")
                    h.update(data)
        newsha=h.hexdigest()
        if candidate.stat().st_size!=SIZE:raise ValueError("Tamanho da imagem mudou")
        stem=NAME+"-antes-textos"
        backup=ARCHIVE/(stem+".fat.gz")
        meta=ARCHIVE/(stem+".txt")
        if backup.exists() or meta.exists():raise ValueError("Reversão já existe")
        info=tmp/meta.name
        info.write_text(f"SHA256 anterior: {EXPECTED}\nSHA256 novo: {newsha}\n"
                        f"BOOT anterior: {backup.name}, offset {OFFSET}, {LENGTH} bytes.\n"
                        "Restaurar em nova cópia da imagem, nunca num cartão.\n")
        sha=tmp/(NAME+".sha256");sha.write_text(f"{newsha}  {IMG.name}\n")
        readme=WORK/(NAME+"-LEIA-ME.txt")
        note=tmp/readme.name
        note.write_text(readme.read_text().rstrip()+"\n\nTexto ao ligar: Bem vindo Felivium OS.\n"
                        "Texto ao desligar normalmente: Adeus, Felivium OS.\n"
                        "A exibição no R36H físico precisa ser confirmada. Não cobre corte\n"
                        "forçado de energia; BIOS, kernel, créditos e expansão preservados.\n")
        for p in (archive,info,sha,note):sync(p)
        for src,dst in ((archive,backup),(info,meta),(candidate,IMG),(sha,WORK/sha.name),(note,readme)):
            os.replace(src,dst)
        if digest(IMG)!=newsha:raise ValueError("SHA256 da imagem final divergiu")
        print(f"{newsha}  {IMG.name}")
        print("Região externa à partição BOOT idêntica byte a byte; sem imagem duplicada.")

if __name__=="__main__":main()
