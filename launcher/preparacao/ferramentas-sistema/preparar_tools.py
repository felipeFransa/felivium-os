#!/usr/bin/python3
"""Deriva scripts exatos do dArkOSen, só para uma pasta nova de saída."""
import argparse, hashlib, re
from pathlib import Path
HASHES={
 "finish.sh": "b72ef09a8a28db2ae3b472a8bb6bb3e1e17cbe209cd117716e54f210065b7ac2",
 "toggle_wifi.sh": "28e4819f584033df09728d664df16bc3c26d096bef33aaae02933fd095268f5f",
 "BT Manager.sh": "24f65064c70ca86ab177a485df7142e3588e015926119c9c41821c038736ac55",
}
def read_exact(src, name):
    f=src/name
    if f.is_symlink() or not f.is_file(): raise ValueError(f"arquivo de origem não regular: {name}")
    data=f.read_bytes()
    valid={HASHES[name]}
    if name=="finish.sh":
        valid.add("81a316c847a41550e67ce08348918baefd29d052261fee1b8d9516a58fa2b908")
    if hashlib.sha256(data).hexdigest() not in valid: raise ValueError(f"versão desconhecida: {name}")
    return data.decode("utf-8")

def wifi(data):
    # O release oficial tem o primeiro if de OTG sem fi (bash -n falha).
    token = '    chmod +x /usr/local/bin/wifi-usb-old-scheme.sh\n'
    if data.count(token)!=1: raise ValueError("trecho OTG inesperado")
    data=data.replace(token,token+"    fi\n")
    data,n=re.subn(r'^\tif \[\[ -f "/root/es_original_backup" \]\]; then\n(?:.*\n)*?^\tfi\n','',data,flags=re.M)
    if n!=2: raise ValueError("o Wi-Fi não contém as duas atualizações opcionais de frontend esperadas")
    tail='if [ ! -f /tmp/game-running ]; then\n    touch /tmp/es-restart\n    killall emulationstation\nfi'
    if not data.rstrip().endswith(tail): raise ValueError("final do Wi-Fi inesperado")
    return data.rstrip()[:-len(tail)].rstrip()+"\n"

def bluetooth(data):
    def patch(pattern,n,text=''):
        nonlocal data
        data,k=re.subn(pattern,text,data,flags=re.M)
        if k!=n: raise ValueError(f"o Bluetooth contém outra versão do bloco: {pattern}")
    patch(r'^\tif \[\[ "\$restart_ES" == "1" \]\]; then\n\t\ttouch /tmp/es-restart\n\t\tpkill [^\n]+\n\tfi\n',1)
    patch(r'^    if \[ -f "\$ES_CONF" \]; then\n        if grep -q .+AudioCard[^\n]+\n(?:.*\n)*?^    fi\n',1)
    patch(r'^\tif \[ -f "\$ES_CONF" \]; then\n\t\tsed -i .+AudioCard[^\n]+\n\t\tchown ark:ark "\$ES_CONF"\n\t\trestart_ES="1"\n\tfi\n',1)
    patch(r'^\s*restart_ES="1"\n',1)
    patch(r'^Before=emulationstation[.]service$',1,'Before=felivium.service')
    return data

def materialize(source, dest):
    files={n:read_exact(source,n) for n in HASHES}
    outputs={"finish.sh":Path(__file__).with_name("finish.sh").read_text(),
             "toggle_wifi.sh":wifi(files["toggle_wifi.sh"]),
             "BT Manager.sh":bluetooth(files["BT Manager.sh"])}
    if any(x in value for value in outputs.values() for x in ("killall emulationstation","/tmp/es-restart","Before=emulationstation.service")):
        raise ValueError("instrução de frontend inesperada")
    dest.mkdir()
    for name,txt in outputs.items():
        f=dest/name
        with f.open("x") as h: h.write(txt)
        f.chmod(0o755)
    print("\n".join(f"{hashlib.sha256((dest/n).read_bytes()).hexdigest()}  {n}" for n in outputs))

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--originais",type=Path,required=True)
    parser.add_argument("--saida-nova",type=Path,required=True)
    a=parser.parse_args()
    try: materialize(a.originais,a.saida_nova)
    except (OSError,ValueError) as e: parser.error(str(e))
