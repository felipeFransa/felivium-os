#!/usr/bin/env python3
"""Exercise the normal launcher + real RetroArch on a private Xvfb display."""
from pathlib import Path
import json
import os
import select
import shutil
import subprocess
import sys
import tempfile
import time

BASE=Path(__file__).resolve().parents[1]
CORE=Path("/usr/lib/x86_64-linux-gnu/libretro/mgba_libretro.so")
TOOLS=Path(sys.argv[1]).resolve()
CAPTURE=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else None

def poll(cb,label,seconds=7):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        result=cb()
        if result:return result
        time.sleep(.075)
    raise AssertionError(label)

def run_one(tmp,rom,label):
    data=tmp/label
    data.mkdir()
    copy=data/"test.gba"
    shutil.copyfile(rom,copy)
    for folder in ["config/retroarch","states","saves","home","runtime"]:
        (data/folder).mkdir(parents=True,exist_ok=True)
    catalog={
        "home":["teste"],"games":[{
        "id":"teste","title":label,"short":label,"lines":[label,""],"category":"gba",
        "platform":"GBA","genre":"RPG","cover":[38,135,80],
        "launch":{"kind":"retroarch","rom":str(copy),"core":str(CORE)}}]
    }
    (data/"catalogo.json").write_text(json.dumps(catalog))
    config=data/"config/retroarch/retroarch.cfg"
    conf={"input_driver":"x","input_joypad_driver":"null","video_driver":"gl","video_context_driver":"x","audio_driver":"null",
          "libretro_info_path":"/usr/share/libretro/info","libretro_directory":str(CORE.parent),
          "log_verbosity":"true","libretro_log_level":"3","language":"0",
          "video_threaded":"false","video_vsync":"true","fastforward_ratio":"1.0",
          "core_info_cache_enable":"false","history_list_enable":"false","cheevos_enable":"false",
          "core_options_path":str(data/"core.cfg"),"savefile_directory":str(data/"saves"),
          "savestate_directory":str(data/"states"),"input_enable_hotkey":"nul"}
    config.write_text("".join(f'{k} = "{v}"\n' for k,v in conf.items()))
    (data/"runtime").chmod(0o700)
    env=dict(os.environ,XDG_RUNTIME_DIR=str(data/"runtime"),WAYLAND_DISPLAY="felivium-nao-existe",HOME=str(data/"home"),XDG_CONFIG_HOME=str(data/"config"),
             XDG_DATA_HOME=str(data/"data"),SDL_VIDEODRIVER="x11",SDL_AUDIODRIVER="dummy",SDL_RENDER_DRIVER="software",LIBGL_ALWAYS_SOFTWARE="1",
             LD_LIBRARY_PATH=str(TOOLS/"usr/lib/x86_64-linux-gnu"))
    deny=subprocess.DEVNULL
    with open(data/"xvfb.log","w") as xlog,open(data/"launcher.log","w") as log:
        r,w=os.pipe()
        xvfb=subprocess.Popen([TOOLS/"usr/bin/Xvfb","-displayfd",str(w),"-screen","0","1280x900x24",
                                "-nolisten","tcp","-ac"],env=env,pass_fds=(w,),stdout=xlog,stderr=xlog)
        os.close(w)
        try:
            if not select.select([r],[],[],5)[0]:raise AssertionError("Xvfb não subiu")
            display=os.read(r,24).strip().decode()
            if not display:raise AssertionError((data/"xvfb.log").read_text())
            env["DISPLAY"]=":"+display
            def x(*args):
                return subprocess.run([TOOLS/"usr/bin/xdotool",*args],env=env,
                    text=True,stdout=subprocess.PIPE,stderr=deny,timeout=2).stdout.strip()
            def find(name):return next(iter(x("search","--onlyvisible","--name",name).splitlines()),None)
            def emu():
                for wid in x("search","--onlyvisible","--name",".").splitlines():
                    title=x("getwindowname",wid)
                    if title and title!="Felivium OS" and ("RetroArch" in title or "mGBA" in title):return wid
            def key(win,*names):
                x("windowfocus",win)
                x("key","--clearmodifiers","--delay","100",*names)
            app=subprocess.Popen([BASE/"target/debug/felivium-launcher","--catalog",data/"catalogo.json"],
                                 cwd=data,env=env,stdout=log,stderr=log,start_new_session=True)
            try:
                launch=poll(lambda:find("^Felivium OS$"),"launcher não abriu")
                key(launch,"Return","Return")
                ra=poll(emu,"RetroArch não abriu")
                time.sleep(1.15)
                key(ra,"p")
                poll(lambda:find("^Felivium OS$"),"pausa não apareceu")
                key(launch,"Down","Return")
                state=poll(lambda:next(iter((data/"data").rglob("test.state")),None),"estado não salvo")
                assert state.stat().st_size>100
                if CAPTURE and label=="Pokémon FireRed":
                    from PIL import ImageGrab
                    time.sleep(.38)
                    xy=dict(line.split("=",1) for line in x("getwindowgeometry","--shell",launch).splitlines() if "=" in line)
                    left,top,width,height=(int(xy[key]) for key in ("X","Y","WIDTH","HEIGHT"))
                    assert (width,height)==(1024,768)
                    ImageGrab.grab(bbox=(left,top,left+width,top+height),xdisplay=env["DISPLAY"]).save(CAPTURE)
                key(launch,"Down","Return")
                poll(lambda:"Loading state" in (data/"launcher.log").read_text(errors="replace"),
                  "RetroArch não iniciou o carregamento")
                time.sleep(.65)
                assert "Failed to load state" not in (data/"launcher.log").read_text(errors="replace")
                key(launch,"Escape")
                poll(lambda:not find("^Felivium OS$"),"não retomou")
                key(ra,"p")
                poll(lambda:find("^Felivium OS$"),"segunda pausa não abriu")
                key(launch,"Down","Down","Down","Return","Right","Return")
                poll(lambda:not emu() and find("^Felivium OS$"),"não voltou ao launcher")
                key(launch,"Escape")
                assert app.wait(timeout=4)==0
            except Exception:
                print("Janelas:",[(i,x("getwindowname",i)) for i in x("search","--onlyvisible","--name",".").splitlines()],file=sys.stderr)
                print((data/"launcher.log").read_text(errors="replace")[-9000:],file=sys.stderr)
                raise
            finally:
                if app.poll() is None:
                    import signal
                    os.killpg(app.pid,signal.SIGTERM)
                    try:app.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        os.killpg(app.pid,signal.SIGKILL)
                        app.wait(timeout=4)
        finally:
            os.close(r)
            xvfb.terminate()
            xvfb.wait(timeout=4)
    print(f"{label}: pausa, estado, carregamento, retomada e saída via UI, sem saves do usuário",flush=True)

with tempfile.TemporaryDirectory(prefix="felivium-pausa-x11-") as folder:
    games=sorted((BASE/"jogos/gba").glob("Pokemon*.gba"))
    assert len(games)==2
    for n,rom in enumerate(games,1):run_one(Path(folder),rom,("Pokémon FireRed","Pokémon LeafGreen")[n-1])
