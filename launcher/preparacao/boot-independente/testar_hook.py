import hashlib, io, os, pathlib, subprocess, tarfile, tempfile
from gerar_hook import generate, ASSETS

src=pathlib.Path(__file__).parent
unit=(src/'felivium.service').read_text()
old="""#!/bin/bash
    install -m 0755 FELIVIUM.ELF /opt/felivium/felivium-launcher.new
    mv -f /opt/felivium/felivium-launcher.new /opt/felivium/felivium-launcher
    if [ -f RETROARCH.ELF ]; then
        install -m 0755 RETROARCH.ELF /opt/felivium/retroarch-felivium.new
        mv -f /opt/felivium/retroarch-felivium.new /opt/felivium/retroarch-felivium
    fi
    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new
/boot/expandtoexfat.sh
"""
def digest(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def scenario(mode):
 with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d)
    for name in ("boot/felivium","opt","etc/systemd/system/multi-user.target.wants","var/backups","sbin","dev"):
        (root/name).mkdir(parents=True,exist_ok=True)
    stage=root/"boot/felivium"
    units=root/"etc/systemd/system"; wants=units/"multi-user.target.wants"
    utf="unidade antiga\n"
    (units/"emulationstation.service").write_text(utf)
    (wants/"emulationstation.service").symlink_to("../emulationstation.service")
    bindir=root/"sbin"
    mock=bindir/"systemctl"
    mock.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$FIXTURE/log"\n[ "$MODE" != "fail-stop" ] || [ "$1" != "--no-block" ]\n')
    mock.chmod(0o755)
    (root/"boot/expandtoexfat.sh").write_text('printf "expand\\n" >> "$FIXTURE/log"\n')
    (stage/"RETROARCH.ELF").write_bytes(b'RA64')
    with tarfile.open(stage/"FELBOOT.TGZ","w:gz") as archive:
        members=ASSETS+(("../escape",) if mode=="traversal" else ())
        for name in members:
            data=(b"\x7fELF\x02\x01"+b"\0"*12+b"\xb7\x00") if name in ASSETS[:2] else b"#!/bin/sh\nexit 0\n"
            info=tarfile.TarInfo(name); info.size=len(data); archive.addfile(info,io.BytesIO(data))
    manifest=stage/"SHA256SUMS"
    manifest.write_text("".join(f"{digest(stage/name)}  {name}\n" for name in ("FELBOOT.TGZ","RETROARCH.ELF")))
    sha=digest(manifest); tarsha=digest(stage/"FELBOOT.TGZ")
    if mode=="bad-hash":
        (stage/"RETROARCH.ELF").write_bytes(b'corrompido')
    hook=generate(old,unit,sha,tarsha)
    # Replace only device/storage paths; never invoke host systemctl.
    for path in ("/boot/felivium","/boot/expandtoexfat.sh","/opt/felivium","/etc/systemd/system",
                 "/var/backups/felivium-boot","/dev/tty1"):
        hook=hook.replace(path,str(root)+path)
    script=root/"hook.sh"; script.write_text(hook)
    out=subprocess.run(["bash",str(script)],env={**os.environ,"PATH":f"{bindir}:/usr/bin:/bin","FIXTURE":str(root),"MODE":mode},capture_output=True)
    log=(root/"log").read_text()
    assert os.readlink(units/"emulationstation.service")=="/dev/null"
    assert not (wants/"emulationstation.service").is_symlink()
    assert (root/"var/backups/felivium-boot/emulationstation.service").read_text()==utf
    assert log.startswith("--no-block stop emulationstation.service\n")
    assert not (root/"escape").exists()
    if mode=="fail-stop":
        assert out.returncode==1 and "expand" not in log
    elif mode=="ok":
        assert out.returncode==0 and log.endswith("expand\n"), out.stderr
        target=root/"opt/felivium"
        assert (target/"BOOT-INDEPENDENTE.OK").read_text().strip()==sha
        assert (target/"retroarch-felivium").read_bytes()==b"RA64"
        assert (wants/"felivium.service").is_symlink()
    else:
        assert out.returncode==0 and log.endswith("expand\n"), out.stderr
        assert not (root/"opt/felivium/BOOT-INDEPENDENTE.OK").exists()
        assert (root/"opt/felivium/boot-entry.sh").is_file()
        assert not any((root/"opt/felivium"/x).exists() for x in (*ASSETS,"retroarch-felivium"))
for mode in ("ok","bad-hash","traversal","fail-stop"):
    scenario(mode)
print("4/4: aplicação, hash inválido, caminho proibido, falha de bloqueio.")
