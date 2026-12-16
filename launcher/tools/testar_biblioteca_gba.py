#!/usr/bin/env python3
"""Teste local com cópias, sem tocar em saves, configurações ou controle do usuário."""
import hashlib
import os
import select
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

from PIL import Image

BASE = Path(__file__).resolve().parents[1]
BIN = BASE / "target/debug/felivium-launcher"
CORE = Path("/usr/lib/x86_64-linux-gnu/libretro/mgba_libretro.so")
INFO = Path("/usr/share/libretro/info")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def retroarch_session(sandbox, rom, env):
    if not (INFO / "mgba_libretro.info").is_file():
        raise RuntimeError("Metadados do núcleo mGBA necessários para testar GET_STATUS")
    folder = sandbox / rom.stem
    folder.mkdir()
    settings = {
        "video_driver": "sdl2", "video_threaded": "false", "audio_driver": "null",
        "input_driver": "sdl2", "input_joypad_driver": "null", "input_autodetect_enable": "false",
        "pause_nonactive": "false", "stdin_cmd_enable": "true", "network_cmd_enable": "false",
        "cheevos_enable": "false", "network_remote_enable": "false",
        "config_save_on_exit": "false", "autosave_interval": "0", "fastforward_ratio": "1.0",
        "libretro_directory": str(CORE.parent), "libretro_info_path": str(INFO),
        "core_info_cache_enable": "false", "history_list_enable": "false",
        "core_options_path": str(folder / "core-options.cfg"),
    }
    for key in ("savefile_directory", "savestate_directory", "system_directory", "cache_directory",
                "rgui_config_directory", "playlist_directory", "content_history_dir", "log_dir"):
        settings[key] = str(folder)
    config = folder / "retroarch.cfg"
    config.write_text("".join(f'{k} = "{v}"\n' for k, v in settings.items()))

    args = ["retroarch", "--config", str(config), "--max-frames=360", "-L", str(CORE), str(rom)]
    with subprocess.Popen(args, cwd=folder, env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        def send(line):
            p.stdin.write(line + b"\n")
            p.stdin.flush()

        try:
            time.sleep(0.6)
            previous = None
            for expected in (b"PLAYING", b"PAUSED", b"PLAYING"):
                if expected == b"PAUSED" or previous == b"PAUSED":
                    send(b"PAUSE_TOGGLE")
                    time.sleep(0.20)
                send(b"GET_STATUS")
                if not select.select([p.stdout], [], [], 1.5)[0]:
                    raise RuntimeError("Tempo limite esperando resposta do RetroArch")
                response = p.stdout.readline(4096)
                assert response.startswith(b"GET_STATUS " + expected + b" "), response
                previous = expected
            assert p.wait(12) == 0, p.stderr.read(4096)
        finally:
            if p.poll() is None:
                p.terminate()
                try:
                    p.wait(3)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
    print(f"{rom.name}: rodando → pausado → rodando; saída normal", flush=True)


def main():
    originals = sorted((BASE / "jogos/gba").glob("Pokemon*.gba"))
    assert len(originals) == 2
    before = {p: digest(p) for p in originals}
    with tempfile.TemporaryDirectory(prefix="felivium-biblioteca-") as path:
        sandbox = Path(path)
        games = sandbox / "jogos/gba"
        games.mkdir(parents=True)
        arts = sandbox / "assets/capas/gba"
        arts.mkdir(parents=True)
        shutil.copyfile(BASE / "catalogo.json", sandbox / "catalogo.json")
        for src in originals:
            shutil.copyfile(src, games / src.name)
        env = dict(os.environ, SDL_VIDEODRIVER="dummy", SDL_RENDER_DRIVER="software",
                   SDL_AUDIODRIVER="dummy", XDG_CONFIG_HOME=path, XDG_CACHE_HOME=path, XDG_DATA_HOME=path)

        def preview(name):
            file = sandbox / (name + ".bmp")
            subprocess.run([str(BIN), "--preview-library-gba", str(file)], check=True, cwd=sandbox, env=env, timeout=5)
            with Image.open(file) as frame:
                return frame.convert("RGB")

        # Filename order is FireRed, then LeafGreen. The second rectangle must keep
        # the fallback when only FireRed has an asset.
        none = preview("sem-capas")
        shutil.copyfile(BASE / "assets/capas/gba/firered.png", arts / "firered.png")
        first = preview("uma-capa")
        assert first.crop((48, 237, 224, 412)).tobytes() != none.crop((48, 237, 224, 412)).tobytes()
        assert first.crop((236, 237, 412, 412)).tobytes() == none.crop((236, 237, 412, 412)).tobytes()
        print("Biblioteca: FireRed exibe capa; LeafGreen exibe nome sem capa.", flush=True)
        for src in originals:
            retroarch_session(sandbox, games / src.name, env)
    assert {p: digest(p) for p in originals} == before
    print("Os arquivos originais permanecem idênticos.")


if __name__ == "__main__":
    main()
