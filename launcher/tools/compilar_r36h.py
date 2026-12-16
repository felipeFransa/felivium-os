#!/usr/bin/env python3
"""Build ARM64 offline using development libraries from the selected target image."""
import argparse
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

TARGET = "aarch64-unknown-linux-gnu"
PROJECT = Path(__file__).resolve().parent.parent
VARS = ("PKG_CONFIG_PATH", "PKG_CONFIG_PATH_" + TARGET.replace("-", "_"),
        "PKG_CONFIG_LIBDIR_" + TARGET.replace("-", "_"),
        "PKG_CONFIG_SYSROOT_DIR_" + TARGET.replace("-", "_"), "TARGET_PKG_CONFIG_PATH",
        "TARGET_PKG_CONFIG_LIBDIR", "TARGET_PKG_CONFIG_SYSROOT_DIR")

def run(args, env=None):
    return subprocess.check_output([str(a) for a in args], env=env, cwd=PROJECT, text=True).strip()

def checked(root, path):
    path = path.resolve(strict=True)
    if not path.is_relative_to(root):
        raise ValueError(f"caminho sai do sysroot: {path}")
    return path

def arm64(path):
    if not re.search(r"Machine:\s+AArch64\b", run(["readelf", "-h", path])):
        raise ValueError(f"não é ELF ARM64: {path}")

def glibc_versions(path):
    return set(re.findall(r"\bGLIBC_\d+(?:\.\d+)+\b", run(["readelf", "-V", path])))

def preflight(args):
    root = args.sysroot.resolve(strict=True)
    if not root.is_dir() or root == Path("/"):
        raise ValueError("forneça um sysroot dedicado, não a raiz do Ubuntu")
    if not (root/"usr").is_dir():
        raise ValueError("sysroot incompleto: sem /usr")
    cc = shutil.which(args.cc)
    if cc is None:
        raise ValueError(f"compilador ausente: {args.cc}")
    if not run([cc, "-dumpmachine"]).startswith("aarch64"):
        raise ValueError(f"{cc} não compila para AArch64")
    std = Path(run(["rustc", "--print", "target-libdir", "--target", TARGET]))
    if not any(std.glob("libstd-*.rlib")):
        raise ValueError(f"Rust alvo {TARGET} não instalado para este compilador")
    pc = checked(root, args.sdl_pc_dir)
    if not (pc/"sdl2.pc").is_file():
        raise ValueError("sdl2.pc não encontrado na pasta de desenvolvimento indicada")
    sdl = checked(root, args.sdl_library)
    libc = checked(root, args.libc)
    arm64(sdl)
    arm64(libc)
    env = dict(os.environ)
    for name in VARS + ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "LIBRARY_PATH", "CPATH",
                         "C_INCLUDE_PATH", "CPLUS_INCLUDE_PATH"):
        env.pop(name, None)
    env.update(PKG_CONFIG_LIBDIR=str(pc), PKG_CONFIG_SYSROOT_DIR=str(root),
               PKG_CONFIG_ALLOW_CROSS="1", PKG_CONFIG="/usr/bin/pkg-config")
    flags = shlex.split(run(["/usr/bin/pkg-config", "--cflags", "--libs", "sdl2"], env))
    if not any(f.startswith("-L") and Path(f[2:]).resolve() == sdl.parent for f in flags):
        raise ValueError(f"sdl2.pc não aponta para a biblioteca ARM64 fornecida: {flags}")
    for flag in flags:
        if flag.startswith(("-I", "-L")):
            checked(root, Path(flag[2:]))
    return root, cc, sdl, libc, env

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sysroot", type=Path, required=True)
    parser.add_argument("--sdl-pc-dir", type=Path, required=True)
    parser.add_argument("--sdl-library", type=Path, required=True)
    parser.add_argument("--libc", type=Path, required=True)
    parser.add_argument("--cc", default="aarch64-linux-gnu-gcc")
    parser.add_argument("--saida", type=Path, help="pasta nova de pacote; omitir para só validar")
    args = parser.parse_args()
    try:
        root, cc, sdl, libc, env = preflight(args)
        print(f"Alvo ARM64 validado: {root}; SDL2: {sdl}", flush=True)
        if args.saida is None:
            return 0
        if os.path.lexists(args.saida):
            raise ValueError("a pasta de saída já existe")
        with tempfile.TemporaryDirectory(prefix="felivium-arm64-") as tmp:
            work = Path(tmp)
            linker = work/"linker"
            linker.write_text("#!/bin/sh\nexec " + shlex.quote(cc) + " " +
                              shlex.quote("--sysroot=" + str(root)) + " " +
                              shlex.quote("-Wl,-rpath-link," + str(sdl.parent)) + ' "$@"\n')
            linker.chmod(0o700)
            env["CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER"] = str(linker)
            subprocess.run(["cargo", "build", "--offline", "--locked", "--release",
                            "--target", TARGET, "--target-dir", str(work/"target")],
                           env=env, cwd=PROJECT, check=True)
            binary = work/"target"/TARGET/"release"/"felivium-launcher"
            arm64(binary)
            missing = glibc_versions(binary) - glibc_versions(libc)
            if missing:
                raise ValueError("glibc do alvo não fornece: " + ", ".join(sorted(missing)))
            subprocess.run([sys.executable, PROJECT/"tools"/"preparar_port_r36h.py",
                            "--binario", binary, "--saida", args.saida], cwd=PROJECT, check=True)
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f"Build ARM64 não concluído: {exc}", file=sys.stderr)
        return 1

if __name__ == "__main__":
    sys.exit(main())
