"""Somente leitura: identifica arquivos GBA sem ativar regras."""
import argparse
import hashlib
import sys
from pathlib import Path
KNOWN = {
    "a104896da0047abe8bee2a6e3f4c7290": "Original USA: referência para validar o piloto.",
    "dcd84f2cd26e40cfbc4c332677774473": "Tradução em português ZMC v1.0: mapeamento por validar.",
}
p = argparse.ArgumentParser(description=__doc__)
p.add_argument("rom", type=Path)
rom = p.parse_args().rom
try:
    if rom.suffix.lower() != ".gba":
        raise ValueError("Informe o arquivo .gba descompactado.")
    with rom.open("rb") as data:
        head = data.read(192)
        if len(head) != 192 or head[0xb2] != 0x96:
            raise ValueError("Cabeçalho Game Boy Advance inválido.")
        data.seek(0)
        digest = hashlib.file_digest(data, "md5").hexdigest()
    print("MD5:", digest)
    print(KNOWN.get(digest, "Versão não reconhecida. Não habilite o piloto neste arquivo."))
    sys.exit(0 if digest in KNOWN else 2)
except (OSError, ValueError) as exc:
    print(exc, file=sys.stderr)
    sys.exit(1)
