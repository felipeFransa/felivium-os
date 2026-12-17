#!/usr/bin/python3
"""Compõe o hook da cópia de teste. Não escreve imagens, partições ou serviços."""
import argparse,re
from pathlib import Path
ASSETS=(
 "felivium-launcher", "felivium-boot-ui", "supervisor.sh", "recuperacao.py",
 "abrir-recuperacao.sh", "iniciar-com-limite.py", "energia-recuperacao.sh",
 "primeira-inicializacao.py", "abrir-preparo.sh",
)
EXTRACT=r'''    work=$(mktemp -d "$opt/.boot-stage.XXXXXXXX")
    trap 'rm -rf -- "$work"' EXIT
    /usr/bin/python3 - "$work" <<'PY_STAGE'
from pathlib import Path
import sys, tarfile, shutil
allowed = @ASSETS@
root = Path(sys.argv[1])
seen = set()
with tarfile.open("FELBOOT.TGZ", "r|gz") as archive:
    for member in archive:
        if member.name not in allowed or member.name in seen or not member.isfile():
            raise SystemExit("Felivium: conteúdo de boot inesperado")
        if member.size < 1 or member.size > 16 * 1024 * 1024:
            raise SystemExit("Felivium: arquivo de boot fora do limite")
        with archive.extractfile(member) as src, (root / member.name).open("xb") as dst:
            shutil.copyfileobj(src, dst)
        if (root / member.name).stat().st_size != member.size:
            raise SystemExit("Felivium: conteúdo de boot incompleto")
        if member.name in {"felivium-launcher","felivium-boot-ui"}:
            with (root / member.name).open("rb") as f:
                flags = f.read(20)
            if flags[:6] != b"\x7fELF\x02\x01" or flags[18:20] != b"\xb7\x00":
                raise SystemExit("Felivium: arquitetura de boot inesperada")
        seen.add(member.name)
if seen != set(allowed):
    raise SystemExit("Felivium: faltam arquivos no pacote")
PY_STAGE
    for asset in @SHELL_ASSETS@; do
        install -m 0755 "$work/$asset" "$opt/$asset.felivium-new"
        mv -fT "$opt/$asset.felivium-new" "$opt/$asset"
    done
'''
HEAD=r'''#!/bin/bash
# Composição da imagem de teste; primeiro boot e expansão do firmware são separados.
set -u
felivium_stage=/boot/felivium
opt=/opt/felivium
units=/etc/systemd/system
stamp=$opt/BOOT-INDEPENDENTE.OK
# Preserve only the first original snapshot; never restore it automatically.
proteger_frontend() (
    set -eu
    install -d -m 0755 "$opt" "$units/multi-user.target.wants" /var/backups/felivium-boot
    if [ -f "$units/emulationstation.service" ] && [ ! -L "$units/emulationstation.service" ] &&
       [ ! -f /var/backups/felivium-boot/emulationstation.service ]; then
        cp -p "$units/emulationstation.service" /var/backups/felivium-boot/emulationstation.service
    fi
    ln -sfn /dev/null "$units/.felivium-mask-tmp"
    mv -fT "$units/.felivium-mask-tmp" "$units/emulationstation.service"
    rm -f "$units/multi-user.target.wants/emulationstation.service"
    # An old start job may already be queued behind firstboot. Cancel it, no wait.
    systemctl --no-block stop emulationstation.service
    systemctl daemon-reload
)
proteger_frontend
mask_status=$?
if [ "$mask_status" -ne 0 ]; then
    printf '%s\n' 'Felivium: não foi possível bloquear a sessão herdada. Expansão suspensa nesta inicialização.' >&2
    exit 1
fi
# Independent fail-closed console; no shell, power action or legacy frontend.
cat > "$opt/.boot-entry-new" <<'ENTRY'
#!/bin/sh
if [ -f /opt/felivium/BOOT-INDEPENDENTE.OK ] && [ -x /opt/felivium/supervisor.sh ]; then
    exec /opt/felivium/supervisor.sh
fi
printf '\nFELIVIUM OS | Recuperação\nNão foi possível verificar os arquivos de inicialização.\nO menu anterior não foi aberto. Preserve o cartão original.\n'
exit 0
ENTRY
chmod 0755 "$opt/.boot-entry-new" && mv -fT "$opt/.boot-entry-new" "$opt/boot-entry.sh" || exit 1
cat > "$units/.felivium-unit-new" <<'UNIT'
@UNIT@
UNIT
chmod 0644 "$units/.felivium-unit-new" &&
    mv -fT "$units/.felivium-unit-new" "$units/felivium.service" &&
    ln -sfn ../felivium.service "$units/multi-user.target.wants/felivium.service" || exit 1
systemctl daemon-reload || exit 1
(
    set -eu
    cd "$felivium_stage"
    printf '%s  %s\n' '@HASH@' SHA256SUMS | sha256sum --quiet -c -
    sha256sum --strict --quiet -c SHA256SUMS
    printf '%s  %s\n' '@FELBOOT_HASH@' FELBOOT.TGZ | sha256sum --quiet -c -
    if [ "$(cat "$stamp" 2>/dev/null || true)" = '@HASH@' ]; then exit 0; fi
    rm -f "$stamp"
'''
TAIL=r'''
    if [ -f "$units/boot_volume.service" ] && [ ! -L "$units/boot_volume.service" ] &&
        grep -qx 'After=emulationstation.service' "$units/boot_volume.service" &&
        grep -qx 'WantedBy=emulationstation.service' "$units/boot_volume.service" &&
        grep -qx 'ExecStart=/usr/local/bin/boot_volume.sh' "$units/boot_volume.service"; then
        if [ ! -f /var/backups/felivium-boot/boot_volume.service ]; then
            cp -p "$units/boot_volume.service" /var/backups/felivium-boot/boot_volume.service
        fi
        sed -e 's/^After=emulationstation.service$/After=felivium.service/' \
            -e 's/^WantedBy=emulationstation.service$/WantedBy=felivium.service/' \
            "$units/boot_volume.service" > "$units/.felivium-volume-new"
        chmod 0644 "$units/.felivium-volume-new"
        mv -fT "$units/.felivium-volume-new" "$units/boot_volume.service"
    fi
    systemctl daemon-reload
    printf '%s\n' '@HASH@' > "$opt/.boot-stamp-new"
    mv -fT "$opt/.boot-stamp-new" "$stamp"
)
stage_status=$?
if [ "$stage_status" -ne 0 ]; then
    rm -f "$stamp"
    printf '%s\n' 'Felivium: pacote não confirmado; recuperação independente após a expansão.' >&2
fi
# Mantém partições, DTB, mídia, expansão e eventual(s) reinício(s) do firmware.
exec /bin/bash /boot/expandtoexfat.sh > /dev/tty1 2>&1
'''
def generate(legacy, unit, digest, tar_digest):
 if not all(re.fullmatch("[0-9a-f]{64}",h) for h in (digest, tar_digest)):
    raise ValueError("informe SHA-256 exato do manifesto")
 start='    install -m 0755 FELIVIUM.ELF'
 end='    install -m 0755 iniciar.sh'
 if legacy.count(start)!=1 or legacy.count(end)!=1 or legacy.count('/boot/expandtoexfat.sh')!=1:
    raise ValueError("hook antigo diferente da imagem auditada")
 keep=legacy[legacy.index(start):legacy.index(end)]
 keep="\n".join(keep.split("\n")[2:])
 if any(x in keep for x in ("emulationstation.service","/boot/FELIVIUM-STOCK","iniciar.sh")):
    raise ValueError("dependência de frontend na seção de dados")
 add=EXTRACT.replace("@ASSETS@", repr(ASSETS)).replace("@SHELL_ASSETS@", " ".join(ASSETS))
 line="ExecStart=/opt/felivium/supervisor.sh"
 if unit.count(line)!=1 or "emulationstation" in unit.lower(): raise ValueError("unidade independente inválida")
 unit=unit.replace(line,"ExecStart=/opt/felivium/boot-entry.sh").strip()
 return (HEAD+add+keep+TAIL).replace("@UNIT@",unit).replace("@HASH@",digest).replace("@FELBOOT_HASH@",tar_digest)
if __name__=="__main__":
 p=argparse.ArgumentParser(description=__doc__)
 for x in ("hook-original","unidade","saida"): p.add_argument("--"+x,type=Path,required=True)
 p.add_argument("--sha256-manifesto",required=True)
 p.add_argument("--sha256-felboot",required=True)
 a=p.parse_args()
 with a.saida.open("x") as f:
    f.write(generate(a.hook_original.read_text(),a.unidade.read_text(),a.sha256_manifesto,a.sha256_felboot))
