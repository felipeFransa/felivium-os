#!/usr/bin/python3
"""Ativa o Felivium exclusivamente numa árvore rootfs de uma imagem offline."""
import argparse, hashlib, json, os, re, tempfile
from pathlib import Path

ASSETS = (
    "felivium-launcher", "felivium-boot-ui", "supervisor.sh",
    "abrir-recuperacao.sh", "recuperacao.py", "iniciar-com-limite.py",
    "energia-recuperacao.sh", "primeira-inicializacao.py", "abrir-preparo.sh",
)

def normal(path):
    return path.is_file() and not path.is_symlink()

def safe_dir(root, relative):
    dest = root
    for part in Path(relative).parts:
        dest /= part
        if dest.is_symlink() or (dest.exists() and not dest.is_dir()):
            raise ValueError(f"diretório inválido: {dest}")
    return dest

def regular_target(path):
    if path.is_symlink() or (path.exists() and not path.is_file()):
        raise ValueError(f"destino inválido: {path}")

def elf_aarch64(file):
    with file.open("rb") as f:
        header = f.read(20)
    return header[:6] == b"\x7fELF\x02\x01" and header[18:20] == b"\xb7\0"

def require_unmounted_tree(root):
    # A pasta de trabalho pode estar sob um sistema de arquivos normal;
    # não pode ela própria ser uma montagem nem conter submontagens.
    rows = Path("/proc/self/mountinfo").read_text().splitlines()
    for row in rows:
        fields = row.split()
        if len(fields) < 5:
            continue
        mount = Path(re.sub(r"\\([0-7]{3})", lambda m: chr(int(m[1], 8)), fields[4]))
        if mount == root or root in mount.parents:
            raise ValueError(f"montagem detectada na árvore de preparo: {mount}")

def apply(root, bundle, verify_elf=elf_aarch64):
    if root.is_symlink():
        raise ValueError("a raiz offline não pode ser um link")
    root = root.resolve(strict=True)
    if root == Path("/") or (root / "etc").samefile("/etc"):
        raise ValueError("a raiz ativa não pode ser preparada")
    require_unmounted_tree(root)
    if any((root / prefix).is_symlink() for prefix in ("etc", "opt")):
        raise ValueError("raiz offline inválida")
    system = safe_dir(root, "etc/systemd/system")
    wants = safe_dir(root, "etc/systemd/system/multi-user.target.wants")
    opt = safe_dir(root, "opt/felivium")
    backup = safe_dir(root, "var/backups/felivium-boot-offline")
    inherited = system / "emulationstation.service"
    inherited_enable = wants / "emulationstation.service"
    firstboot = system / "firstboot.service"
    volume = system / "boot_volume.service"
    new = system / "felivium.service"
    enabled = wants / "felivium.service"
    if not (normal(firstboot) and b"/boot/firstboot.sh" in firstboot.read_bytes()
            and normal(inherited) and normal(volume) and wants.is_dir()):
        raise ValueError("a raiz não corresponde à base esperada")
    if not inherited_enable.is_symlink() or os.readlink(inherited_enable) not in (
            "/etc/systemd/system/emulationstation.service", "../emulationstation.service"):
        raise ValueError("ativação herdada inesperada; revise a imagem")
    if backup.exists() or new.exists() or new.is_symlink() or enabled.exists() or enabled.is_symlink():
        raise ValueError("esta árvore já foi preparada")
    page = bundle / "felivium.service"
    if not normal(page) or not all(normal(bundle / x) for x in ASSETS):
        raise ValueError("pacote incompleto ou link inesperado")
    if any(not verify_elf(bundle / x) for x in ASSETS[:2]):
        raise ValueError("os dois binários devem ser ELF AArch64")
    for x in ASSETS:
        regular_target(opt / x)
    vol = volume.read_text()
    if vol.count("emulationstation.service") != 2 or "/usr/local/bin/boot_volume.sh" not in vol:
        raise ValueError("unidade de volume inesperada")
    corrected = vol.replace("After=emulationstation.service", "After=felivium.service")
    corrected = corrected.replace("WantedBy=emulationstation.service", "WantedBy=felivium.service")
    files = {"emulationstation.service": inherited.read_bytes(),
             "boot_volume.service": volume.read_bytes()}
    for x, data in files.items():
        if not data:
            raise ValueError(f"arquivo original vazio: {x}")
    backup.mkdir(parents=True)
    for x, data in files.items():
        (backup / x).write_bytes(data)
    (backup / "estado.json").write_text(json.dumps({
        "enable_original": os.readlink(inherited_enable),
        "sha256_firstboot": hashlib.sha256(firstboot.read_bytes()).hexdigest(),
    }, indent=2)+"\n")
    # Preparar os destinos antes de trocar o serviço; só se usa em cópia descartável.
    opt.mkdir(parents=True, exist_ok=True)
    for x in ASSETS:
        put(opt / x, (bundle / x).read_bytes(), 0o755)
    put(volume, corrected.encode(), 0o644)
    put(new, page.read_bytes(), 0o644)
    os.symlink("../felivium.service", enabled)
    # Mask also blocks explicit starts/relaunch attempts from old utilities.
    tmp = system / ".felivium-mask-temp"
    os.symlink("/dev/null", tmp)
    os.replace(tmp, inherited)
    inherited_enable.unlink()

def put(path, data, mode):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as file:
        temp = Path(file.name)
        try:
            file.write(data)
            file.flush()
            os.fchmod(file.fileno(), mode)
            os.fsync(file.fileno())
            os.replace(temp, path)
        finally:
            temp.unlink(missing_ok=True)

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--rootfs-offline", type=Path, required=True)
    p.add_argument("--pacote-local-validado", type=Path, required=True)
    p.add_argument("--confirmar-copia-descartavel", action="store_true", required=True)
    a = p.parse_args()
    try:
        apply(a.rootfs_offline, a.pacote_local_validado)
    except (OSError,ValueError) as e:
        p.error(str(e))
