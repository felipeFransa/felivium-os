#!/usr/bin/env python3
"""Rode com dbus-run-session -- python3 tools/testar_shell_isolado.py."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

BASE = Path(__file__).resolve().parent.parent
TEST = "screens::system::isolated::preferences_and_volume_from_shell"


def main():
    compiled = subprocess.run(["cargo", "test", "--offline", "--no-run", "--message-format=json"],
                              cwd=BASE, check=True, text=True, stdout=subprocess.PIPE, timeout=60)
    executable = next(msg["executable"] for msg in map(json.loads, compiled.stdout.splitlines())
                      if msg.get("executable") and msg.get("profile", {}).get("test"))
    with tempfile.TemporaryDirectory(prefix="felivium-audio-", dir="/tmp") as temp:
        root = Path(temp)
        for sub in ("config", "state", "cache", "data", "runtime"):
            (root / sub).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(root/"runtime"), PIPEWIRE_RUNTIME_DIR=str(root/"runtime"),
                   PIPEWIRE_REMOTE="pipewire-0", XDG_CONFIG_HOME=str(root/"config"), XDG_STATE_HOME=str(root/"state"),
                   XDG_CACHE_HOME=str(root/"cache"), XDG_DATA_HOME=str(root/"data"), HOME=str(root), LC_ALL="C")
        processes = []

        def launch(args):
            processes.append(subprocess.Popen(args, env=env, cwd=root, stdout=log, stderr=log))

        def run(args):
            return subprocess.run(args, env=env, cwd=root, text=True, capture_output=True, timeout=10)

        with (root/"daemons.log").open("w+") as log:
            try:
                launch(["/usr/bin/pipewire"])
                for _ in range(50):
                    if (root/"runtime/pipewire-0").is_socket():
                        break
                    time.sleep(.05)
                assert (root/"runtime/pipewire-0").is_socket(), "PipeWire temporário não iniciou"
                launch(["/usr/bin/wireplumber", "-p", "policy"])
                result = run(["/usr/bin/pw-cli", "create-node", "adapter",
                              "{ factory.name=support.null-audio-sink node.name=felivium_test_sink "
                              "node.description=FeliviumTest media.class=Audio/Sink object.linger=true audio.position=[ FL FR ] }"])
                assert result.returncode == 0, result.stderr
                for _ in range(40):
                    result = run(["/usr/bin/wpctl", "inspect", "@DEFAULT_AUDIO_SINK@"])
                    if 'node.name = "felivium_test_sink"' in result.stdout:
                        break
                    time.sleep(.08)
                assert 'node.name = "felivium_test_sink"' in result.stdout, "Saída padrão não é o dispositivo de teste"
                result = run([executable, "--ignored", "--exact", TEST])
                print(result.stdout, end="")
                assert result.returncode == 0 and "1 passed" in result.stdout, result.stderr
            except Exception:
                log.seek(0)
                print(log.read()[-3500:])
                raise
            finally:
                for process in reversed(processes):
                    process.terminate()
                    try:
                        process.wait(3)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()


if __name__ == "__main__":
    main()
