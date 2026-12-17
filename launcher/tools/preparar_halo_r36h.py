#!/usr/bin/env python3
"""Monta um candidato novo de Halo para a Biblioteca → Ports do Felivium."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

REV = "28f5427f7ae953ee6e813618705baf569fef0f27"
PAYLOAD = (
    "halo", "halo_guest.elf", "halo_extract.py", "halo_screen.py",
    "config.default.toml", "brokers.txt", "LICENSE.txt", "THIRD-PARTY-NOTICES.txt",
)
TEMPLATE = Path(__file__).resolve().parents[1] / "preparacao/ports-nativos/halo.iniciar.sh"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(repo, catalog, output):
    data = json.loads(catalog.read_text(encoding="utf-8"))
    games = data["games"]
    if not isinstance(games, list) or len(games) >= 10000:
        raise ValueError("O catálogo não aceita mais jogos.")
    if any(g["id"] == "halo-ce-r36h" for g in games):
        raise ValueError("Halo já está nesse catálogo. Nada foi sobrescrito.")
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(prefix=".halo-", dir=output.parent) as staging:
        base = Path(staging) / "candidato"
        target = base / "ports/felivium/halo-ce"
        target.mkdir(parents=True)
        hashes = []
        for name in PAYLOAD:
            payload = subprocess.check_output([
                "git", "-C", str(repo), "show", f"{REV}:roms/ports/halo/{name}"
            ])
            if name in {"halo", "halo_guest.elf"} and (
                payload[:6] != b"\x7fELF\x02\x01" or payload[18:20] != b"\xb7\x00"
            ):
                raise ValueError(f"{name} não é um binário ARM64.")
            path = target / name
            path.write_bytes(payload)
            path.chmod(0o755 if name in {"halo", "halo_guest.elf"} else 0o644)
            hashes.append(f"{digest(payload)}  {name}")
        script = TEMPLATE.read_text(encoding="utf-8").replace("@PAYLOAD_HASHES@", "\n".join(hashes))
        (target / "iniciar.sh").write_bytes(script.encode())
        (target / "iniciar.sh").chmod(0o755)
        game = dict(
            id="halo-ce-r36h", title="Halo: Combat Evolved", short="Halo",
            lines=["Halo:", "Combat Evolved"], category="ports", platform="Ports",
            genre="Tiro em primeira pessoa", year=2001, cover=[37, 70, 81],
            description="Port nativo ARM64. Requer uma imagem ISO/XISO do disco original de Xbox, na pasta ports/felivium/halo-ce. A versão de PC não é compatível.",
            launch=dict(kind="port", entry="halo-ce/iniciar.sh", sha256=digest(script.encode())),
        )
        games.append(game)
        (base / "catalogo.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        (base / "entrada-halo.json").write_text(json.dumps(game, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        output.mkdir()
        for path in base.iterdir():
            path.rename(output / path.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--firmware", type=Path, required=True)
    parser.add_argument("--catalogo", type=Path, required=True)
    parser.add_argument("--saida", type=Path, required=True)
    a = parser.parse_args()
    prepare(a.firmware, a.catalogo, a.saida)
    print(a.saida)
