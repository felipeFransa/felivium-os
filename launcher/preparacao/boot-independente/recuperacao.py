#!/usr/bin/python3
"""UI independente. Nenhum comando externo, nenhum acesso de escrita."""
import argparse
import glob
import os
import select
import struct
import sys
import termios
import time
import tty

EVENT = struct.Struct("@llHHi")  # native struct input_event (AArch64)
KEYS = {103: "prev", 108: "next", 544: "prev", 545: "next"}
PATH = "/dev/input/by-path/"
PADS = (
    "platform-ff300000.usb-usb-0:1.2:1.0-event-joystick",
    "platform-odroidgo2-joypad-event-joystick",
    "platform-odroidgo3-joypad-event-joystick",
    "platform-gameforce-gamepad-joystick",
    "platform-singleadc-joypad-event-joystick",
)
CENTER = {-1: "prev", 0: None, 1: "next"}

def map_event(event_type, code, value, south_is_a=False):
    if event_type == 1 and value == 1:
        if code in (304, 305):  # GPIO stock: A=EAST, B=SOUTH; USB alternate swaps
            return "ok" if (code == 304) == south_is_a else "back"
        return KEYS.get(code)
    if event_type == 3 and code == 17:  # ABS_HAT0Y
        return CENTER.get(value)
    return None

class Menu:
    def __init__(self, previous, rescue_only=False, power=True):
        self.items = [("Encerrar sem alterar nada", 0)]
        if not rescue_only:
            self.items.append(("Tentar abrir o Felivium uma vez", 67))
        if previous:
            self.items.append(("Abrir a versão anterior uma vez", 65))
        if power:
            self.items.extend((("Reiniciar console", 68), ("Desligar console", 69)))
        self.index, self.confirm = 0, False

    def action(self, key):
        if key == "back":
            if self.confirm:
                self.confirm = False
            else:
                return 0
        if key in ("prev", "next"):
            self.index = (self.index + (1 if key == "next" else -1)) % len(self.items)
            self.confirm = False
        if key == "ok":
            code = self.items[self.index][1]
            if code not in (65, 67, 68, 69) or self.confirm:
                return code
            self.confirm = True
        return None

    def draw(self, status):
        print("\x1b[2J\x1b[HRecuperação do Felivium\n")
        print("Solicitada manualmente." if status == 64 else "O sistema recusou a ação de energia." if status == 127 else f"O Felivium não abriu normalmente (código {status}).")
        print("↑ / ↓ Navegar    A Confirmar    B Voltar\n")
        for i, (label, _code) in enumerate(self.items):
            print((" > " if i == self.index else "   ") + label)
        if self.confirm:
            print("\nPressione A mais uma vez para confirmar, ou B para cancelar.")
        print("\nNenhum arquivo de boot será alterado.", flush=True)

def pads():
    names = [PATH + name for name in PADS]
    if os.path.exists(PATH + "platform-fe5b0000.i2c-event"):
        names.append(PATH + "platform-fe5b0000.i2c-event")
    fds, found = {}, set()
    for name in names:
        identity = os.path.realpath(name)
        if identity in found:
            continue
        try:
            fd = os.open(name, os.O_RDONLY | os.O_NONBLOCK | os.O_CLOEXEC)
        except OSError:
            continue
        found.add(identity)
        fds[fd] = "usb-usb" in name
    return fds

def run(status, previous, rescue_only, power):
    if not sys.stdout.isatty():
        print("Recuperação independente: sem console ativo. Resgate: marcador FELIVIUM-RECUPERACAO em BOOT e reinicie.", file=sys.stderr)
        return 0
    fds = pads()
    keyboard = sys.stdin.fileno() if sys.stdin.isatty() else None
    state = termios.tcgetattr(keyboard) if keyboard is not None else None
    try:
        if state is not None:
            tty.setcbreak(keyboard)
        menu = Menu(previous, rescue_only, power)
        menu.draw(status)
        deadline = time.monotonic() + 120
        while fds or keyboard is not None:
            wait = deadline - time.monotonic()
            if wait <= 0:
                return 0
            reads = list(fds) + ([keyboard] if keyboard is not None else [])
            for fd in select.select(reads, [], [], wait)[0]:
                try:
                    data = os.read(fd, EVENT.size * 16)
                except BlockingIOError:
                    continue
                except OSError:
                    data = b""
                if not data:
                    if fd == keyboard:
                        keyboard = None
                    else:
                        del fds[fd]
                        os.close(fd)
                    continue
                if fd == keyboard:
                    key = {b"\x1b[A": "prev", b"\x1b[B": "next", b"k": "prev", b"j": "next",
                           b"\n": "ok", b"\r": "ok", b"a": "ok", b"b": "back"}.get(data)
                    keys = (key,)
                else:
                    keys = (map_event(ty, code, value, fds[fd])
                            for _s, _us, ty, code, value in EVENT.iter_unpack(data))
                for key in keys:
                    if not key:
                        continue
                    answer = menu.action(key)
                    if answer is not None:
                        return answer
                    menu.draw(status)
                    deadline = time.monotonic() + 120
        return 0
    finally:
        if state is not None:
            termios.tcsetattr(sys.stdin.fileno(), termios.TCSADRAIN, state)
        for fd in fds:
            os.close(fd)

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("status", type=int)
    parser.add_argument("previous", type=int, choices=(0, 1))
    parser.add_argument("--rescue-only", action="store_true")
    parser.add_argument("--sem-energia", action="store_true")
    args = parser.parse_args()
    raise SystemExit(run(args.status, bool(args.previous), args.rescue_only, not args.sem_energia))
