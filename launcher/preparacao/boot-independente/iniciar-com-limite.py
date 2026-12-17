#!/usr/bin/python3
"""Uma tentativa; prazo só até o launcher confirmar o primeiro frame."""
import os, select, signal, subprocess, sys, time

def start(cmd, limit):
    rd, wr = os.pipe()
    p = None
    def stop(*_):
        if p is not None and p.poll() is None:
            try: os.killpg(p.pid, signal.SIGTERM)
            except ProcessLookupError: pass
    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    try:
        try:
            p = subprocess.Popen(cmd, start_new_session=True, pass_fds=(wr,),
                env={**os.environ, "FELIVIUM_READY_FD": str(wr)})
        except OSError as e:
            print(f"felivium-supervisor: launcher indisponível: {e}", file=sys.stderr)
            return 126
        finally:
            os.close(wr)
        deadline = time.monotonic() + limit
        received = False
        while p.poll() is None:
            left = deadline - time.monotonic()
            if left <= 0:
                print("felivium-supervisor: primeiro quadro não confirmado a tempo", file=sys.stderr)
                stop()
                try: p.wait(2)
                except subprocess.TimeoutExpired:
                    try: os.killpg(p.pid, signal.SIGKILL)
                    except ProcessLookupError: pass
                    p.wait()
                return 124
            if select.select([rd], [], [], min(left, .05))[0]:
                token = os.read(rd, 1)
                if token == b"1":
                    received = True
                    break
                if not token: time.sleep(min(left, .05))
        status = p.wait()
        if status == 0 and not received:
            # Still drain a token if the launcher painted and exited rapidly.
            received = bool(select.select([rd], [], [], 0)[0]) and os.read(rd, 1) == b"1"
            if not received: return 125
        return status if status >= 0 else 128 - status
    finally:
        os.close(rd)

if __name__ == "__main__":
    raise SystemExit(start(sys.argv[2:], float(sys.argv[1])))
