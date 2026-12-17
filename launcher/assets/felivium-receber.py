#!/usr/bin/env python3
"""Manually paired, short-lived LAN inbox for Felivium Connect. No shell/commands."""
from __future__ import annotations

import argparse
import base64
import binascii
import ctypes
import errno
import hashlib
import hmac
import ipaddress
import json
import os
import pwd
import re
import secrets
import selectors
import socket
import ssl
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

MAX_BYTES = 2 * 1024 ** 3
CHUNK = 128 * 1024
NETWORKS = tuple(ipaddress.IPv4Network(value) for value in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))
HEX64 = re.compile(r"[0-9a-f]{64}\Z")
SIZE = re.compile(r"(0|[1-9][0-9]{0,9})\Z")
ENCODED_NAME = re.compile(r"[A-Za-z0-9_-]{1,344}\Z")
WINDOWS_DEVICE = re.compile(r"(?:CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³])(?:\.|$)", re.IGNORECASE)
RENAME_NOREPLACE = 1

def private_ip(value: str, allow_loopback: bool = False) -> str:
    ip = ipaddress.IPv4Address(value)
    if not (any(ip in subnet for subnet in NETWORKS) or (allow_loopback and ip == ipaddress.IPv4Address("127.0.0.1"))):
        raise ValueError("informe um IPv4 privado da rede local")
    return str(ip)

def detect_private_ip() -> str:
    # UDP connect ordinarily sends no packets, but the default route could
    # be a public/VPN route. Read Linux routes and inquire only on private
    # routes to avoid binding the wrong interface when possible.
    routes = []
    with open("/proc/net/route", encoding="ascii") as stream:
        next(stream, None)
        for text in stream:
            f = text.split()
            if len(f) < 8:
                continue
            if int(f[3], 16) & 1 == 0:
                continue
            to_address = lambda raw: ipaddress.IPv4Address(bytes.fromhex(raw)[::-1])
            dst, gw, mask = map(to_address, (f[1], f[2], f[7]))
            if any(dst in n for n in NETWORKS) and int(mask):
                address = dst + 1
            elif any(gw in n for n in NETWORKS):
                address = gw
            else:
                continue
            routes.append((dst != ipaddress.IPv4Address("0.0.0.0"), int(f[6]), f[0], str(address)))
    for _, _, _, address in sorted(routes):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
                sock.connect((address, 1))
                return private_ip(sock.getsockname()[0])
        except (ValueError, OSError):
            continue
    raise ValueError("não encontrei um IPv4 privado; use --ip")

def tls_for(ip: str) -> tuple[ssl.SSLContext, bytes]:
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    with tempfile.TemporaryDirectory(prefix="felivium-lan-tls-") as d:
        key, cert = (Path(d) / f for f in ("key.pem", "cert.pem"))
        subprocess.run(["openssl", "req", "-newkey", "rsa:2048", "-x509", "-sha256", "-nodes",
                        "-days", "1", "-subj", "/CN=Felivium Connect",
                        "-addext", f"subjectAltName=IP:{ip}", "-keyout", str(key), "-out", str(cert)],
                       check=True, timeout=20, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL)
        ctx.load_cert_chain(cert, key)
        der = ssl.PEM_cert_to_DER_cert(cert.read_text(encoding="ascii"))
    return ctx, der

def clean_name(header: str) -> str:
    if not ENCODED_NAME.fullmatch(header):
        raise ValueError("nome inválido")
    try:
        raw = base64.b64decode(header + "=" * (-len(header) % 4), altchars=b"-_", validate=True)
        name = raw.decode("utf-8")
    except (UnicodeError, binascii.Error) as error:
        raise ValueError("nome inválido") from error
    if base64.urlsafe_b64encode(raw).rstrip(b"=").decode("ascii") != header:
        raise ValueError("nome inválido")
    # Safe basename on Linux, macOS, Windows and the SD card.
    if (not 1 <= len(raw) <= 240 or name.startswith((".", " ")) or name.endswith((" ", "."))
        or any(c in '/\\:*?"<>|' or unicodedata.category(c).startswith("C") for c in name)
        or WINDOWS_DEVICE.match(name)):
        raise ValueError("nome inválido")
    return name

def commit_no_replace(directory: int, temporary: str, final: str) -> None:
    # Atomic on Linux filesystems that implement this flag, including current
    # kernel exFAT. Never silently fall back to rename() or hard links.
    libc = ctypes.CDLL(None, use_errno=True)
    try:
        commit = libc.renameat2
    except AttributeError as error:
        raise OSError(errno.ENOSYS, "renameat2 indisponível") from error
    commit.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    commit.restype = ctypes.c_int
    if commit(directory, os.fsencode(temporary), directory, os.fsencode(final), RENAME_NOREPLACE):
        code = ctypes.get_errno()
        raise OSError(code, os.strerror(code))

def publish(directory: int, temporary: str, final: str) -> str:
    try:
        commit_no_replace(directory, temporary, final)
        return final
    except OSError as error:
        if error.errno not in {errno.ENOSYS, errno.EINVAL, errno.EOPNOTSUPP}:
            raise
    # Older exFAT/FUSE drivers may not support RENAME_NOREPLACE or hard links.
    # An EXCLUSIVE fresh directory encloses this rename without replacing anyone.
    # Use a receipt instead of breaking atomicity by copying into a visible file.
    try:
        os.stat(final, dir_fd=directory, follow_symlinks=False)
    except FileNotFoundError:
        pass
    else:
        raise FileExistsError(final)
    receipt = "Recebido-" + secrets.token_hex(12)
    os.mkdir(receipt, 0o700, dir_fd=directory)
    published = False
    try:
        sub = os.open(receipt, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=directory)
        try:
            if os.listdir(sub):
                raise FileExistsError(receipt)
            os.rename(temporary, final, src_dir_fd=directory, dst_dir_fd=sub)
            published = True
        finally:
            os.close(sub)
    finally:
        if not published:
            try:
                os.rmdir(receipt, dir_fd=directory)
            except OSError:
                pass
    return f"{receipt}/{final}"

CARTAO_INBOX = Path("/roms/felivium/recebidos")
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC

def open_card_inbox(path: Path) -> int:
    # Permission bits on FAT are mount-wide; only opt in for the one directory
    # on the console's actual ROM card. No generic shared-directory bypass.
    if os.fspath(path) != os.fspath(CARTAO_INBOX):
        raise ValueError("--cartao-felivium aceita somente /roms/felivium/recebidos")
    try:
        uid = pwd.getpwnam("ark").pw_uid
    except KeyError as error:
        raise ValueError("recepção do cartão só é permitida ao usuário ark") from error
    if uid != os.geteuid():
        raise ValueError("recepção do cartão só é permitida ao usuário ark")
    with open("/proc/self/mountinfo", encoding="ascii") as stream:
        for line in stream:
            left, right = line.strip().split(" - ", 1)
            fields, fs_info = left.split(), right.split()
            if fields[4] == "/roms":
                kind, device = fs_info[:2]
                if fields[3] != "/":
                    raise ValueError("EASYROMS não está montado diretamente em /roms")
                if kind == "fuseblk" and re.fullmatch(r"/dev/mmcblk[0-9]+p[0-9]+", device):
                    # Early exFAT userspace drivers identify as fuseblk. Ask lsblk
                    # for the exact block device to avoid treating every FUSE fs as exFAT.
                    result = subprocess.run(["/usr/bin/lsblk", "-n", "-d", "-o", "FSTYPE", device],
                                            capture_output=True, text=True, timeout=3, check=False)
                    kind = result.stdout.strip().casefold() if result.returncode == 0 else ""
                if kind not in {"exfat", "fuse.exfat"}:
                    raise ValueError("/roms não é um volume exFAT reconhecido")
                break
        else:
            raise ValueError("EASYROMS não está montado em /roms")
    card = os.open("/roms", DIR_FLAGS)
    try:
        parent = os.open("felivium", DIR_FLAGS, dir_fd=card)
        try:
            card_stat, parent_stat = os.fstat(card), os.fstat(parent)
            if parent_stat.st_dev != card_stat.st_dev or parent_stat.st_uid != uid:
                raise ValueError("pasta felivium não pertence ao usuário ark no volume /roms")
            try:
                os.mkdir("recebidos", 0o700, dir_fd=parent)
            except FileExistsError:
                pass
            inbox = os.open("recebidos", DIR_FLAGS, dir_fd=parent)
            target = os.fstat(inbox)
            if target.st_dev != card_stat.st_dev or target.st_uid != uid:
                os.close(inbox)
                raise ValueError("caixa de entrada não pertence ao usuário ark no volume /roms")
            return inbox
        finally:
            os.close(parent)
    finally:
        os.close(card)

class Inbox:
    def __init__(self, path: Path, card=False):
        if card:
            self.fd = open_card_inbox(path)
            return
        # The dedicated directory is operator-selected; refuse a symlink at its root.
        path.mkdir(mode=0o700, exist_ok=True)
        self.fd = os.open(path, DIR_FLAGS)
        st = os.fstat(self.fd)
        if st.st_uid != os.geteuid() or st.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
            os.close(self.fd)
            raise ValueError("a caixa de entrada precisa pertencer ao usuário e não permitir gravação de outros usuários")

    def close(self):
        os.close(self.fd)

    def receive(self, handler, name, size, expected):
        temporary = ".felivium-partial-" + secrets.token_hex(16)
        fd = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                     0o600, dir_fd=self.fd)
        try:
            checksum = hashlib.sha256()
            remaining = size
            with os.fdopen(fd, "wb") as stream:
                while remaining:
                    if time.monotonic() >= handler.server.deadline or handler.server.closed.is_set():
                        raise TimeoutError
                    block = handler.rfile.read1(min(CHUNK, remaining))
                    if not block:
                        raise EOFError
                    checksum.update(block)
                    stream.write(block)
                    remaining -= len(block)
                if not hmac.compare_digest(checksum.hexdigest(), expected):
                    raise ValueError("SHA-256 não confere")
                stream.flush()
                os.fsync(stream.fileno())
            if time.monotonic() >= handler.server.deadline or handler.server.closed.is_set():
                raise TimeoutError
            return publish(self.fd, temporary, name)
        finally:
            try:
                os.unlink(temporary, dir_fd=self.fd)
            except FileNotFoundError:
                pass

class Pairing:
    def __init__(self):
        self.lock = threading.Lock()
        self.state = "new"
        self.ip = None
        self.token = self.code = None

    def request(self, ip, der):
        with self.lock:
            if self.state != "new":
                return None
            self.token = secrets.token_hex(16)
            raw = hashlib.sha256(der + bytes.fromhex(self.token)).hexdigest()[:16].upper()
            self.code = "-".join(raw[i:i+4] for i in range(0, len(raw), 4))
            self.ip, self.state = ip, "pending"
            return self.token, self.code

    def status(self, ip, authorization):
        with self.lock:
            expected = "Bearer " + (self.token or "")
            if self.token is None or ip != self.ip or authorization is None:
                return None
            if not hmac.compare_digest(authorization.encode("latin-1"), expected.encode("ascii")):
                return None
            return self.state

    def decision(self, state, code):
        with self.lock:
            if self.state == "pending" and hmac.compare_digest(code, self.code.encode("ascii")):
                self.state = state

class Receiver(ThreadingHTTPServer):
    # Threads and connections bounded. Stop shuts down every active socket.
    daemon_threads = True
    allow_reuse_address = False

    def __init__(self, address, ctx, der, inbox, lifetime, events):
        super().__init__(address, Handler)
        self.ctx = ctx
        self.der = der
        self.inbox = inbox
        self.deadline = time.monotonic() + lifetime
        self.pairing = Pairing()
        self.closed = threading.Event()
        self.events = events
        self.slots = threading.BoundedSemaphore(4)
        self.upload = threading.Lock()
        self.connections = set()
        self.connections_lock = threading.Lock()

    def record(self, sock):
        with self.connections_lock:
            if self.closed.is_set():
                return False
            self.connections.add(sock)
            return True

    def discard(self, sock):
        with self.connections_lock:
            self.connections.discard(sock)

    def process_request(self, request, client_address):
        if not self.slots.acquire(blocking=False):
            self.shutdown_request(request)
            return
        if not self.record(request):
            self.slots.release()
            self.shutdown_request(request)
            return
        try:
            super().process_request(request, client_address)
        except BaseException:
            self.discard(request)
            self.slots.release()
            raise

    def process_request_thread(self, raw, address):
        secure = None
        try:
            raw.settimeout(10)
            secure = self.ctx.wrap_socket(raw, server_side=True, do_handshake_on_connect=False)
            self.discard(raw)
            if not self.record(secure):
                return
            secure.do_handshake()
            self.finish_request(secure, address)
        except (ssl.SSLError, OSError):
            pass
        finally:
            self.discard(raw)
            self.shutdown_request(raw)
            if secure is not None:
                self.discard(secure)
                self.shutdown_request(secure)
            self.slots.release()

    def stop_clients(self):
        self.closed.set()
        with self.connections_lock:
            for client in list(self.connections):
                try:
                    client.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass

class Handler(BaseHTTPRequestHandler):
    # HTTP parsing is deliberately narrow; one request per TLS connection.
    protocol_version = "HTTP/1.0"
    server_version = "Felivium/1"
    sys_version = ""

    def log_message(self, *_args):
        # Don't log untrusted paths, headers, addresses, or exception payloads.
        pass

    def send_error(self, code, message=None, explain=None):
        self.reply(code, {"error": "requisição recusada"})

    def handle_expect_100(self):
        self.reply(417, {"error": "Expect não suportado"})
        return False

    def reply(self, code, payload):
        self.close_connection = True
        data = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("Connection", "close")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def header(self, key, required=True):
        values = self.headers.get_all(key, [])
        if not values and not required:
            return None
        if len(values) != 1 or not values[0].isascii() or len(values[0]) > 512:
            raise ValueError("cabeçalho inválido")
        return values[0]

    def preflight(self):
        if self.server.closed.is_set() or time.monotonic() >= self.server.deadline:
            self.reply(403, {"error": "sessão encerrada"})
            return False
        if any(self.headers.get_all(k) for k in ("Transfer-Encoding", "Expect")):
            self.reply(400, {"error": "cabeçalhos não suportados"})
            return False
        return True

    def auth(self):
        try:
            authorization = self.header("Authorization")
        except ValueError:
            return None
        return self.server.pairing.status(self.client_address[0], authorization)

    def do_GET(self):
        if not self.preflight():
            return
        if self.path != "/v1/pair":
            return self.reply(404, {"error": "rota desconhecida"})
        state = self.auth()
        if state == "pending":
            return self.reply(202, {"state": "pending"})
        if state == "approved":
            return self.reply(200, {"state": "approved"})
        return self.reply(403, {"state": "rejected"})

    def do_POST(self):
        if not self.preflight():
            return
        if self.path == "/v1/pair":
            try:
                if self.header("Content-Length", required=False) not in (None, "0"):
                    raise ValueError
            except ValueError:
                return self.reply(400, {"error": "pareamento espera corpo vazio"})
            pair = self.server.pairing.request(self.client_address[0], self.server.der)
            if not pair:
                return self.reply(409, {"error": "já existe uma solicitação nesta sessão"})
            token, code = pair
            self.server.events({"event": "pair", "ip": self.client_address[0], "code": code})
            return self.reply(201, {"token": token})
        if self.path != "/v1/upload":
            return self.reply(404, {"error": "rota desconhecida"})
        if self.auth() != "approved":
            return self.reply(403, {"error": "pareamento não aprovado"})
        try:
            size_text = self.header("Content-Length")
            if not SIZE.fullmatch(size_text):
                raise ValueError("tamanho inválido")
            size = int(size_text)
            if size > MAX_BYTES:
                return self.reply(413, {"error": "arquivo excede 2 GiB"})
            name = clean_name(self.header("X-Felivium-Name"))
            digest = self.header("X-Felivium-SHA256")
            if not HEX64.fullmatch(digest):
                raise ValueError("SHA-256 inválido")
        except ValueError:
            return self.reply(400, {"error": "metadados inválidos"})
        if not self.server.upload.acquire(blocking=False):
            return self.reply(409, {"error": "outro envio está em andamento"})
        try:
            path = self.server.inbox.receive(self, name, size, digest)
            data = {"name": name, "size": size, "sha256": digest}
            if path != name:
                data["path"] = path
            self.server.events({"event": "saved", **data})
            return self.reply(201, data)
        except FileExistsError:
            return self.reply(409, {"error": "arquivo já existe"})
        except ValueError:
            return self.reply(422, {"error": "SHA-256 não confere"})
        except (EOFError, TimeoutError):
            return self.reply(408, {"error": "envio incompleto"})
        except OSError:
            return self.reply(500, {"error": "não foi possível gravar sem substituir arquivos"})
        finally:
            self.server.upload.release()

def run(ip, port, inbox, lifetime):
    ctx, der = tls_for(ip)
    lock = threading.Lock()
    def event(payload):
        with lock:
            print(json.dumps(payload, ensure_ascii=False, separators=(",", ":")), flush=True)
    receiver = Receiver((ip, port), ctx, der, inbox, lifetime, event)
    thread = threading.Thread(target=receiver.serve_forever, kwargs={"poll_interval": 0.15}, daemon=True)
    try:
        thread.start()
        event({"event": "ready", "ip": ip, "port": receiver.server_address[1]})
        pending = bytearray()
        with selectors.DefaultSelector() as sel:
            sel.register(sys.stdin, selectors.EVENT_READ)
            while not receiver.closed.is_set():
                remaining = receiver.deadline - time.monotonic()
                if remaining <= 0:
                    break
                if not sel.select(min(remaining, 1)):
                    continue
                data = os.read(sys.stdin.fileno(), 256)
                if not data:
                    break
                pending.extend(data)
                if len(pending) > 1024:
                    break
                while b"\n" in pending:
                    raw, _, pending = pending.partition(b"\n")
                    command = raw.rstrip(b"\r")
                    if command.startswith(b"approve "):
                        receiver.pairing.decision("approved", command[len(b"approve "):])
                    elif command.startswith(b"reject "):
                        receiver.pairing.decision("rejected", command[len(b"reject "):])
                    elif command == b"stop":
                        return
    finally:
        receiver.stop_clients()
        receiver.shutdown()
        receiver.server_close()
        thread.join(2)
        # Wait briefly for a stopped in-flight request to clean up its private temporary file
        # before returning the directory handle to main().
        end = time.monotonic() + 3
        while time.monotonic() < end:
            with receiver.connections_lock:
                if not receiver.connections:
                    break
            time.sleep(0.02)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ip")
    parser.add_argument("--port", type=int, default=8743)
    parser.add_argument("--inbox", type=Path, required=True)
    parser.add_argument("--cartao-felivium", action="store_true", help="somente o EASYROMS exFAT montado em /roms")
    parser.add_argument("--lifetime", type=int, default=600)
    parser.add_argument("--test-loopback", action="store_true", help=argparse.SUPPRESS)
    a = parser.parse_args()
    try:
        if not (1 <= a.lifetime <= 900) or not (1 <= a.port <= 65535 or a.test_loopback and a.port == 0):
            raise ValueError("porta ou duração inválida")
        ip = private_ip(a.ip, a.test_loopback) if a.ip else detect_private_ip()
        inbox = Inbox(a.inbox, a.cartao_felivium)
        try:
            run(ip, a.port, inbox, a.lifetime)
        finally:
            inbox.close()
        return 0
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"Receptor indisponível: {error}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        return 130

if __name__ == "__main__":
    sys.exit(main())
