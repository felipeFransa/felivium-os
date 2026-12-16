#!/usr/bin/env python3
"""Incorpora mídia e o diagnóstico offline do Zelda em uma cópia da imagem oficial."""
from pathlib import Path
import importlib.util
import re
import sys

tool = Path(__file__).resolve().with_name("montar_imagem_felivium.py")
spec = importlib.util.spec_from_file_location("base_felivium", tool)
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
# Reuse checked FAT tooling and verification; override only the extra files
# and where they are copied. Neither executable runs automatically.
source = tool.read_text()
parser_anchor = '    parser.add_argument("--retroarch-felivium",type=Path)'
payload_anchor = '        files["SHA256SUMS"]="".join('
if source.count(parser_anchor)!=1 or source.count(payload_anchor)!=1:
    sys.exit("Versão inesperada do montador de imagens.")
source = source.replace('    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new', '''    if [ -f SYNTH.WAV ]; then
        install -d -m 0755 /opt/felivium/musica-demo
        install -m 0644 SYNTH.WAV '/opt/felivium/musica-demo/Synth Wave.wav'
        install -m 0644 NOVA.WAV '/opt/felivium/musica-demo/Nova.wav'
        install -m 0644 SPACE.WAV '/opt/felivium/musica-demo/Space Synth Wave.wav'
        install -m 0644 MUSIC.TXT /opt/felivium/musica-demo/CREDITOS.txt
    fi
    if [ -f ZELDAQA.ELF ]; then
        install -m 0755 ZELDAQA.ELF /opt/felivium/zelda-check.new
        mv -f /opt/felivium/zelda-check.new /opt/felivium/zelda-check
        install -m 0644 ZELDA.TXT /opt/felivium/zelda-teste.txt
    fi
    install -m 0755 iniciar.sh /opt/felivium/iniciar.sh.new''', 1)
source = source.replace(parser_anchor, parser_anchor + '\n    parser.add_argument("--zelda-diagnostico",type=Path,required=True)\n    parser.add_argument("--trilha-demo",type=Path)', 1)
source = source.replace('for binary in filter(None,(a.binario,a.retroarch_felivium)):','for binary in filter(None,(a.binario,a.retroarch_felivium,a.zelda_diagnostico)):',1)
source = source.replace(payload_anchor,'''        if a.trilha_demo:
            demo_tracks={"SYNTH.WAV": "Synth Wave.wav", "NOVA.WAV":"Nova.wav", "SPACE.WAV":"Space Synth Wave.wav"}
            for target, title in demo_tracks.items():
                wav=a.trilha_demo/"musicas"/title
                if not ordinary(wav):raise ValueError("Faixa demo ausente: "+title)
                data=wav.read_bytes()
                if len(data)>9_000_000 or data[:4]!=b"RIFF" or data[8:12]!=b"WAVE":
                    raise ValueError("WAV demo inválido: "+title)
                files[target]=data
            credits=a.trilha_demo/"CREDITOS.txt"
            if not ordinary(credits) or credits.stat().st_size>16_000:
                raise ValueError("Créditos ausentes ou inválidos")
            files["MUSIC.TXT"]=credits.read_bytes()
        files["ZELDAQA.ELF"]=a.zelda_diagnostico.read_bytes()
        files["ZELDA.TXT"]=("Felivium: The Minish Cap, piloto offline.\\\\n"
                           "Diagnostico sintetico: /opt/felivium/zelda-check\\\\n"
                           "Nao executa no boot, nao le nem altera a ROM ou saves.\\\\n"
                           "As tres conquistas aguardam validacao da ROM; sem desbloqueios ativos.\\\\n"
                           "Galeria: /roms/felivium/capturas (PNG). Musica: /roms/felivium/musicas (WAV PCM 16 bits).\\\\n").encode()
'''+payload_anchor,1)
logo_args = '    parser.add_argument("--trilha-demo",type=Path)'
if source.count(logo_args) != 1:
    sys.exit("Não encontrei o ponto de configuração da identidade visual.")
source = source.replace(logo_args, logo_args + '\n    parser.add_argument("--logo",type=Path)\n    parser.add_argument("--bateria-fraca",type=Path)', 1)
source = source.replace('import hashlib\n', 'import hashlib\nimport struct\n', 1)
anchor = '        for name,data in {"firstboot.sh":HOOK.encode(),**{"felivium/"+n:d for n,d in files.items()}}.items():'
if source.count(anchor)!=1:
    sys.exit("Não encontrei o ponto de verificação da partição de boot.")
source = source.replace(anchor, '''        visual={}
        for label,path in (("logo.bmp",a.logo),("low_battery.bmp",a.bateria_fraca)):
            if path is None: continue
            if not ordinary(path): raise ValueError("Arte inválida: "+label)
            raw=path.read_bytes()
            if len(raw) not in (2359350,2359352) or raw[:2]!=b"BM" or (
                struct.unpack_from("<I",raw,10)!=(54,) or
                struct.unpack_from("<IiiHHI",raw,14)!=(40,1024,768,1,24,0) or
                struct.unpack_from("<I",raw,2)!=(len(raw),)
            ): raise ValueError("Arte de boot precisa de BMP 1024x768, RGB de 24 bits: "+label)
            local=work/label
            local.write_bytes(raw)
            m("mcopy","-o",local,"::/"+label)
            visual[label]=raw
        for name,data in {"firstboot.sh":HOOK.encode(),**visual,**{"felivium/"+n:d for n,d in files.items()}}.items():''', 1)
exec(compile(source, str(tool), "exec"), {"__name__":"__main__", "__file__":str(tool)})
