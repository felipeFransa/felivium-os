#!/usr/bin/env python3
"""End-to-end tests on synthetic XML and ROM placeholders; executes no imported data."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
from xml.sax.saxutils import escape

from PIL import Image

PROJECT = Path(__file__).resolve().parents[1]
TOOL = PROJECT / "tools/importar_emulationstation.py"
APP = PROJECT / "target/debug/felivium-launcher"
CORE = Path("/usr/lib/x86_64-linux-gnu/libretro/mgba_libretro.so")


def main():
    with tempfile.TemporaryDirectory(prefix="felivium-es-test-") as directory:
        r = Path(directory)
        root, sd2, gamelists = r/"roms", r/"roms2", r/"gamelists"
        for p in [root/"gba/images", root/"psx", root/"ports", sd2/"snes", gamelists/"snes"]:
            p.mkdir(parents=True)
        names = ["Pokémon & Teste.gba", "Oculto.gba"]
        for n in names:
            (root/"gba"/n).write_bytes(b"ROM ficticia")
        # An escaping symlink, a hidden metadata entry and a duplicate path must not import.
        (r/"segredo.gba").write_text("contido apenas fora do root")
        (root/"gba/escape.gba").symlink_to(r/"segredo.gba")
        art = root/"gba/images/capa.jpg"
        Image.new("RGB",(1024,760),(68,119,204)).save(art)
        (root/"gba/gamelist.xml").write_text(f"""<gameList>
          <game><path>./{escape(names[0])}</path><name>Pokémon de Teste</name>
            <genre>RPG</genre><releasedate>20040909T000000</releasedate><favorite>true</favorite>
            <desc>Descrição de exemplo para o Felivium.</desc><image>./images/capa.jpg</image></game>
          <game><path>./{escape(names[0])}</path><name>Duplicado</name></game>
          <game><path>./{names[1]}</path><name>Oculto</name><hidden>true</hidden></game>
          <game><path>./escape.gba</path><name>Escapou</name></game>
          <game><path>../../segredo.gba</path><name>Travessia</name></game></gameList>""", encoding="utf-8")
        p = root/"psx"
        (p/"Clássico.m3u").write_text("Disco 1.chd\nDisco 2.chd\n",encoding="utf-8")
        (p/"Disco 1.chd").write_bytes(b"fake")
        (p/"Disco 2.chd").write_bytes(b"fake")
        (root/"ports/Fake.sh").write_text(f"touch {r/'executado'}\n")
        (sd2/"snes/Um SNES.sfc").write_bytes(b"fake")
        (gamelists/"snes/gamelist.xml").write_text("<gameList><game><path>./Um SNES.sfc</path><name>SNES reconhecido</name></game></gameList>")
        marker = escape(str(r/"executado"))
        systems = r/"es_systems.cfg"
        systems.write_text("<systemList>" + "".join(
            f"<system><name>{key}</name><path>{path}</path><extension>{ext}</extension><command>touch {marker}</command></system>"
            for key,path,ext in [("gba","/roms/gba",".gba"),("psx","/roms/psx",".m3u .chd"),
                                 ("ports","/roms/ports",".sh"),("snes","/roms2/snes",".sfc")]) + "</systemList>")
        common = [sys.executable,str(TOOL),"--sistemas",str(systems),"--map",f"/roms={root}",
                  "--map",f"/roms2={sd2}","--gamelists",str(gamelists)]
        out = r/"resultado"
        args = common + ["--saida",str(out),"--emulador","psx=/usr/bin/true"]
        if CORE.is_file():
            args += ["--retroarch-core",f"gba={CORE}"]
        result = subprocess.run(args,check=True,capture_output=True,text=True,timeout=10)
        counts = json.loads(result.stdout)
        assert counts["por_plataforma"] == {"GBA":1,"PS1":1,"SNES":1}, counts
        assert counts["contagens"]["duplicatas"] == 1 and counts["contagens"]["discos_agrupados"] == 2
        manifest = json.loads((out/"catalogo.json").read_text())
        games = {g["platform"]:g for g in manifest["games"]}
        gba = games["GBA"]
        assert gba["year"]==2004 and gba["favorite"] and "Descrição" in gba["description"]
        if CORE.is_file():
            assert gba["launch"]["rom"]==str(root/"gba"/names[0])
        with Image.open(out/gba["artwork"]) as img:
            assert img.format=="PNG" and img.width==512
        assert "Ports" not in games
        assert games["PS1"]["launch"]["app"]=="duckstation"
        assert games["SNES"]["launch"]=={"kind":"unconfigured"}
        assert not (r/"executado").exists()
        env = dict(os.environ,SDL_VIDEODRIVER="dummy",SDL_RENDER_DRIVER="software")
        bmp = r/"biblioteca.bmp"
        subprocess.run([str(APP),"--catalog",str(out/"catalogo.json"),"--preview-library",str(bmp)],
                       check=True, env=env, cwd=r, timeout=5)
        with Image.open(bmp) as frame:
            assert frame.size==(1024,768)
        # No ROMs in the second run; preview-only must never enable launch.
        (root/"gba"/names[0]).unlink()
        meta = r/"metadados"
        subprocess.run(common+["--metadata-only","--sem-capas","--saida",str(meta)],
                       check=True,capture_output=True,timeout=5)
        only = json.loads((meta/"catalogo.json").read_text())
        assert 1<=len(only["home"])<=4
        assert all(g["launch"]["kind"]=="unconfigured" for g in only["games"])
        subprocess.run([str(APP),"--catalog",str(meta/"catalogo.json"),"--preview-details",str(r/"detalhes.bmp")],
                       check=True,env=env,cwd=r,timeout=5)
        assert not (r/"executado").exists()
        bad = subprocess.run(common+["--saida",str(out)],capture_output=True,timeout=5)
        assert bad.returncode!=0
        systems.write_text('<!DOCTYPE x [<!ENTITY external SYSTEM "file:///etc/passwd">]><systemList/>')
        bad = subprocess.run(common+["--saida",str(r/"ilegal")],capture_output=True,timeout=5)
        assert bad.returncode!=0 and not (r/"ilegal").exists()
    print("Importação ES: dois cartões, arte redimensionada, favorito, separação de discos, catálogo navegável e XML inerte verificados.")


if __name__ == "__main__":
    main()
