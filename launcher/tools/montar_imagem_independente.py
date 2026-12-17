#!/usr/bin/env python3
"""Cria uma nova imagem de teste. Nunca monta, grava dispositivos ou altera a base."""
import argparse
import gzip
import hashlib
import importlib.util
import io
import os
from pathlib import Path
import re
import shutil
import sys
import stat
import subprocess
import tarfile
import tempfile

BOOT_OFFSET = 16_777_216
BOOT_SIZE = 104_857_600
BASE_SIZE = 7_930_380_288
BASE_SHA256 = "61808b6e44ef2bbf5155e953f683f621760c57d0644183a4fbef21b764df87c9"
BUNDLE_SHA256 = "48b8d6083d32bef575081240e53aa94449a1a728a0a857339ab1e68a8cea904d"
REMOVE = {"felivium/FELIVIUM.ELF", "felivium/iniciar.sh", "felivium/90-felivium.conf"}
CHANGE = {"firstboot.sh", "felivium/SHA256SUMS"}
ADD = {"felivium/FELBOOT.TGZ"}
HOOK = Path(__file__).resolve().parents[1] / "preparacao/boot-independente/gerar_hook.py"
BLOCK = 8 * 1024 * 1024


def plain(path):
    return stat.S_ISREG(path.lstat().st_mode)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def same_range(a, b, off, length):
    with a.open("rb") as af, b.open("rb") as bf:
        af.seek(off)
        bf.seek(off)
        while length:
            n = min(BLOCK, length)
            av, bv = af.read(n), bf.read(n)
            if len(av) != n or av != bv:
                raise ValueError(f"diferença inesperada fora do BOOT: posição {af.tell()}")
            length -= n


def inventory(root):
    result = {}
    for path in root.rglob("*"):
        if path.is_symlink():
            raise ValueError("link inesperado na cópia de inspeção do BOOT")
        if path.is_file():
            result[path.relative_to(root).as_posix()] = digest(path)
        elif not path.is_dir():
            raise ValueError("arquivo especial na inspeção do BOOT")
    return result


def list_bundle(path):
    expected = set("felivium-launcher felivium-boot-ui felivium.service supervisor.sh abrir-recuperacao.sh recuperacao.py iniciar-com-limite.py energia-recuperacao.sh primeira-inicializacao.py abrir-preparo.sh SHA256SUMS SOURCE_COMMIT".split())
    found = {}
    with tarfile.open(path, "r:gz") as tf:
        for member in tf:
            name = member.name.removeprefix("./")
            if name in ("", ".") and member.isdir():
                continue
            if (name not in expected or name in found or not member.isfile()
                    or not (0 < member.size < 8 * 1024 * 1024)):
                raise ValueError(f"entrada inválida no pacote de boot: {name}")
            found[name] = tf.extractfile(member).read()
    if set(found) != expected:
        raise ValueError("pacote de boot incompleto")
    for binario in ["felivium-launcher", "felivium-boot-ui"]:
        h = found[binario]
        if h[:6] != b"\x7fELF\x02\x01" or h[18:20] != b"\xb7\x00":
            raise ValueError("pacote não contém os dois ELF ARM64")
    if not re.fullmatch(rb"e138de8[a-f0-9]{33}\n", found["SOURCE_COMMIT"]):
        raise ValueError("commit inesperado no pacote")
    recorded = {}
    for row in found["SHA256SUMS"].decode("ascii").splitlines():
        match = re.fullmatch(r"([a-f0-9]{64})  ([A-Za-z0-9_.-]+)", row)
        if not match or match[2] in recorded:
            raise ValueError("manifesto inválido no pacote")
        recorded[match[2]] = match[1]
    if recorded != {n: hashlib.sha256(b).hexdigest() for n, b in found.items() if n != "SHA256SUMS"}:
        raise ValueError("conteúdo diverge do manifesto do pacote")
    return found


def generator():
    spec = importlib.util.spec_from_file_location("felivium_boot_hook", HOOK)
    mod = importlib.util.module_from_spec(spec)
    sys.dont_write_bytecode = True
    spec.loader.exec_module(mod)
    return mod


def build_payload(path, files, entries):
    # The external tar archive has already been verified. Use a fresh flat
    # archive without directories, external metadata or irrelevant entries.
    with path.open("xb") as disk, gzip.GzipFile(filename="", mode="wb", fileobj=disk, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as tar:
            for name in sorted(entries):
                data = files[name]
                member = tarfile.TarInfo(name)
                member.size = len(data)
                member.mode = 0o755
                tar.addfile(member, io.BytesIO(data))
    return digest(path)


def assemble(a):
    if (not all(plain(x) for x in (a.base, a.pacote, HOOK))
            or not stat.S_ISREG(a.mtools.stat().st_mode)):
        raise ValueError("base, pacote e ferramentas devem ser arquivos comuns")
    if a.saida.suffix != ".img" or os.path.lexists(a.saida):
        raise ValueError("saída precisa ser um .img novo, não um disco nem um link")
    if a.base.stat().st_size != BASE_SIZE or digest(a.base) != BASE_SHA256:
        raise ValueError("a imagem de origem não é a 0.0.1 de teste auditada")
    bundle_digest = digest(a.pacote)
    if bundle_digest != BUNDLE_SHA256:
        raise ValueError("hash do pacote de boot não é o candidato e138de8 verificado")
    files = list_bundle(a.pacote)
    hook_generator = generator()
    with tempfile.TemporaryDirectory(prefix=".montar-boot-", dir=a.saida.parent) as tmp:
        tmp = Path(tmp)
        boot, img = tmp / "boot.fat", tmp / "candidato.img"
        with a.base.open("rb") as f:
            f.seek(BOOT_OFFSET)
            data = f.read(BOOT_SIZE)
        if len(data) != BOOT_SIZE:
            raise ValueError("partição BOOT truncada")
        boot.write_bytes(data)

        def m(tool, *args):
            exe = a.mtools.absolute().with_name(tool)
            if not exe.samefile(a.mtools):
                raise ValueError("utilitário FAT não corresponde ao mtools informado")
            return subprocess.check_output([exe, "-i", boot, *map(str, args)],
                                           env={**os.environ, "MTOOLSRC": "/dev/null"})

        before, after = tmp / "original", tmp / "verificado"
        before.mkdir()
        after.mkdir()
        m("mcopy", "-s", "::/*", str(before) + "/")
        old = inventory(before)
        if not (REMOVE | CHANGE) <= old.keys() or ADD & old.keys():
            raise ValueError("o estágio de origem não corresponde ao previsto")
        stage = tmp / "FELBOOT.TGZ"
        payload_digest = build_payload(stage, files, hook_generator.ASSETS)
        sha_path = tmp / "SHA256SUMS"
        assets = {k.removeprefix("felivium/"): v for k, v in old.items()
                  if k.startswith("felivium/") and k not in REMOVE | CHANGE}
        assets[stage.name] = payload_digest
        sha_path.write_text("".join(f"{h}  {n}\n" for n, h in sorted(assets.items())), encoding="ascii")
        hook = tmp / "firstboot.sh"
        hook.write_text(hook_generator.generate(
            (before / "firstboot.sh").read_text(encoding="utf-8"),
            files["felivium.service"].decode("utf-8"),
            digest(sha_path), payload_digest
        ), encoding="utf-8")
        subprocess.run(["bash", "-n", hook], check=True)
        m("mdel", *("::/" + n for n in sorted(REMOVE)))
        m("mcopy", stage, "::/felivium/")
        m("mcopy", "-o", sha_path, "::/felivium/SHA256SUMS")
        m("mcopy", "-o", hook, "::/firstboot.sh")
        m("mcopy", "-s", "::/*", str(after) + "/")
        new = inventory(after)
        if old.keys() - new.keys() != REMOVE or new.keys() - old.keys() != ADD:
            raise ValueError("arquivos inesperados adicionados ou retirados no BOOT")
        if {k for k in old.keys() & new.keys() if old[k] != new[k]} != CHANGE:
            raise ValueError("arquivos inesperados alterados no BOOT")
        for n, h in {"felivium/FELBOOT.TGZ": payload_digest,
                     "felivium/SHA256SUMS": digest(sha_path), "firstboot.sh": digest(hook)}.items():
            if new[n] != h:
                raise ValueError(f"falha ao verificar {n}")
        subprocess.run(["cp", "--reflink=auto", "--sparse=always", "--", a.base, img], check=True)
        with img.open("r+b") as target, boot.open("rb") as part:
            target.seek(BOOT_OFFSET)
            shutil.copyfileobj(part, target, length=BLOCK)
            target.flush()
            os.fsync(target.fileno())
            target.seek(BOOT_OFFSET)
            if hashlib.sha256(target.read(BOOT_SIZE)).hexdigest() != digest(boot):
                raise ValueError("partição BOOT gravada incorretamente")
        if img.stat().st_size != BASE_SIZE:
            raise ValueError("a imagem candidata ficou com tamanho divergente")
        same_range(a.base, img, 0, BOOT_OFFSET)
        tail = BOOT_OFFSET + BOOT_SIZE
        same_range(a.base, img, tail, BASE_SIZE - tail)
        result = digest(img)
        os.link(img, a.saida)
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("base", "pacote", "mtools", "saida"):
        p.add_argument("--" + name, required=True, type=Path)
    a = p.parse_args()
    try:
        print(f"{assemble(a)}  {a.saida.name}")
    except (ValueError, OSError, subprocess.CalledProcessError) as e:
        p.error(str(e))


if __name__ == "__main__":
    main()
