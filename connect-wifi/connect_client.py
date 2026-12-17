"""Cliente local do Felivium Connect: identidade confirmada antes do envio."""
from __future__ import annotations

import argparse
import base64
import getpass
import hashlib
import hmac
import http.client
import ipaddress
import json
import os
from pathlib import Path
import re
import ssl
import stat
import sys
import time
from dataclasses import dataclass, field

BLOCK = 256 * 1024
MAX_SIZE = 2 * 1024**3
MAX_REPLY = 16 * 1024
LOCAL = tuple(map(ipaddress.ip_network, ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")))
TOKEN = re.compile(r"[0-9a-f]{32,128}\Z")


class ConnectError(RuntimeError):
    pass


@dataclass(repr=False)
class Pair:
    ip: str
    port: int
    fingerprint: bytes = field(repr=False)
    token: str = field(repr=False)
    code: str
    approved_on_pc: bool = False
    test_loopback: bool = False


def _target(ip: str, port: int, test_loopback: bool = False) -> str:
    try:
        address = ipaddress.IPv4Address(ip.strip())
    except (ValueError, AttributeError) as exc:
        raise ConnectError("Digite o endereço IPv4 que aparece no console.") from exc
    if (not any(address in net for net in LOCAL)
            and not (test_loopback and address == ipaddress.IPv4Address("127.0.0.1"))):
        raise ConnectError("Use o endereço da rede local do console.")
    if not isinstance(port, int) or not 1024 <= port <= 65535:
        raise ConnectError("A porta do console precisa estar entre 1024 e 65535.")
    return str(address)


def _open(ip: str, port: int, expected: bytes | None = None):
    # An ephemeral self-signed cert is authenticated by the out-of-band code.
    # Subsequent connections must match its full fingerprint, never just the code.
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    conn = http.client.HTTPSConnection(ip, port, timeout=15, context=ctx)
    conn.auto_open = 0  # Do not transparently reopen without comparing the certificate.
    try:
        conn.connect()
        cert = conn.sock.getpeercert(binary_form=True)
        if not cert:
            raise ConnectError("O console não apresentou a identificação da sessão.")
        fingerprint = hashlib.sha256(cert).digest()
        if expected is not None and not hmac.compare_digest(expected, fingerprint):
            raise ConnectError("A identidade do console mudou. Pareie novamente e confira o código.")
        return conn, cert, fingerprint
    except (OSError, ssl.SSLError) as exc:
        conn.close()
        raise ConnectError("Não consegui conectar. Abra Receber por Wi‑Fi no console e confira o endereço.") from exc
    except BaseException:
        conn.close()
        raise


def _reply(conn):
    try:
        res = conn.getresponse()
        data = res.read(MAX_REPLY + 1)
        if len(data) > MAX_REPLY:
            raise ConnectError("Resposta do console maior que o esperado.")
        try:
            value = json.loads(data)
        except (ValueError, UnicodeError):
            value = {}
        if not isinstance(value, dict):
            value = {}
        return res.status, value
    except (OSError, http.client.HTTPException) as exc:
        raise ConnectError("A conexão caiu ou o console não respondeu a tempo.") from exc


def _problem(status: int):
    msgs = {
        400: "O console recusou os dados enviados.",
        401: "A sessão expirou. Pareie o console novamente.",
        403: "A conexão não foi autorizada no console ou expirou.",
        409: "Já existe um pedido ou arquivo com esse nome no console.",
        411: "O console não recebeu o tamanho do arquivo.",
        413: "O arquivo é maior que o limite do receptor.",
        422: "A conferência do arquivo falhou. Nada foi salvo como recebido.",
        429: "O console está ocupado. Tente novamente.",
        503: "O receptor não está disponível.",
        507: "O cartão está sem espaço ou não aceitou a escrita.",
    }
    raise ConnectError(msgs.get(status, f"O console respondeu com erro ({status})."))


def begin_pair(ip: str, port: int = 8743, *, test_loopback: bool = False) -> Pair:
    ip = _target(ip, port, test_loopback)
    conn, cert, fp = _open(ip, port)
    try:
        conn.request("POST", "/v1/pair", body=b"", headers={"Connection":"close"})
        status, data = _reply(conn)
        if status != 201:
            _problem(status)
        token = data.get("token")
        if not isinstance(token, str) or not TOKEN.fullmatch(token) or len(token) % 2:
            raise ConnectError("O console devolveu uma sessão inválida.")
        code = hashlib.sha256(cert + bytes.fromhex(token)).hexdigest()[:16].upper()
        code = "-".join(code[i:i+4] for i in range(0,16,4))
        return Pair(ip, port, fp, token, code, test_loopback=test_loopback)
    finally:
        conn.close()


def _paired(pair):
    ip = _target(pair.ip, pair.port, pair.test_loopback)
    return _open(ip, pair.port, pair.fingerprint)[0]


def pair_status(pair: Pair) -> str:
    conn = _paired(pair)
    try:
        conn.request("GET", "/v1/pair", headers={
            "Authorization":"Bearer " + pair.token, "Connection":"close",
        })
        status, data = _reply(conn)
        if status == 202 and data.get("state") == "pending":
            return "pending"
        if status == 200 and data.get("state") == "approved":
            return "approved"
        if status in {401,403}:
            return "rejected"
        _problem(status)
    finally:
        conn.close()


def confirm_code(pair: Pair) -> None:
    """Call only after the PC user explicitly matched the code on the console."""
    pair.approved_on_pc = True


def _filename(name: str) -> str:
    try:
        raw = name.encode("utf-8")
    except UnicodeError as exc:
        raise ConnectError("Escolha um arquivo com nome UTF‑8 válido.") from exc
    if (not 1 <= len(raw) <= 200 or name.startswith(".") or name != name.rstrip(" .")
            or any(c in '<>:"/\\|?*' or ord(c) < 32 or ord(c) == 127 for c in name)):
        raise ConnectError("Renomeie o arquivo: sem nome oculto, barra ou caracteres especiais.")
    return base64.urlsafe_b64encode(raw).decode().rstrip("=")


def _regular(path):
    try:
        fd = os.open(path, os.O_RDONLY | getattr(os,"O_NOFOLLOW",0) | getattr(os,"O_NONBLOCK",0))
        file = os.fdopen(fd,"rb")
        info = os.fstat(file.fileno())
    except OSError as exc:
        raise ConnectError("Não consegui ler esse arquivo local.") from exc
    if not stat.S_ISREG(info.st_mode):
        file.close()
        raise ConnectError("Escolha um arquivo comum, não uma pasta nem um atalho.")
    if not 1 <= info.st_size <= MAX_SIZE:
        file.close()
        raise ConnectError("Escolha um arquivo não vazio de até 2 GiB.")
    return file, info


def _index(info):
    return info.st_dev,info.st_ino,info.st_size,info.st_mtime_ns,info.st_ctime_ns


def send_file(pair: Pair, path: Path,
              progress=lambda done,total: None) -> dict:
    if not pair.approved_on_pc:
        raise ConnectError("Confira o código nas duas telas antes de enviar.")
    if pair_status(pair) != "approved":
        raise ConnectError("Autorize a conexão no console antes de enviar.")
    path = Path(path)
    name = _filename(path.name)
    fd, info = _regular(path)
    with fd:
        total = info.st_size
        digest = hashlib.sha256()
        for chunk in iter(lambda: fd.read(BLOCK), b""):
            digest.update(chunk)
        if _index(info) != _index(os.fstat(fd.fileno())):
            raise ConnectError("O arquivo mudou durante a conferência. Selecione-o novamente.")
        checksum = digest.hexdigest()
        fd.seek(0)
        conn = _paired(pair)
        try:
            conn.putrequest("POST", "/v1/upload")
            for k,v in {
                "Authorization": "Bearer "+pair.token, "X-Felivium-Name": name,
                "X-Felivium-SHA256": checksum, "Content-Length": str(total),
                "Content-Type":"application/octet-stream", "Connection":"close",
            }.items():
                conn.putheader(k,v)
            conn.endheaders()
            done = 0
            progress(done,total)
            while done < total:
                chunk=fd.read(min(BLOCK,total-done))
                if not chunk:
                    raise ConnectError("O arquivo mudou durante a cópia.")
                conn.send(chunk)
                done += len(chunk)
                progress(done,total)
            status, reply = _reply(conn)
            if status not in {200, 201}:
                _problem(status)
            if (reply.get("size"),reply.get("name"),reply.get("sha256")) != (total,path.name,checksum):
                raise ConnectError("O console não confirmou a integridade. Confira a pasta Recebidos.")
            return reply
        except (OSError, http.client.HTTPException) as exc:
            raise ConnectError("O envio foi interrompido. Confira a sessão e o espaço no console.") from exc
        finally:
            conn.close()


def main():
    p=argparse.ArgumentParser(description="Enviar um arquivo ao Felivium pela rede local.")
    p.add_argument("ip",help="endereço exibido no console")
    p.add_argument("arquivo",type=Path)
    p.add_argument("--porta",type=int,default=8743)
    a=p.parse_args()
    try:
        pair=begin_pair(a.ip,a.porta)
        print(f"Confira o código no console: {pair.code}")
        check=getpass.getpass("Digite aqui o código da tela do console e pressione A nele: ")
        if not hmac.compare_digest(re.sub(r"[\s-]+","",check).upper(),pair.code.replace("-","")):
            raise ConnectError("Os códigos não conferem. Nada foi enviado.")
        confirm_code(pair)
        limit=time.monotonic()+45
        while True:
            state=pair_status(pair)
            if state=="approved": break
            if state=="rejected" or time.monotonic()>=limit:
                raise ConnectError("A autorização não foi confirmada a tempo.")
            time.sleep(0.7)
        result=send_file(pair,a.arquivo)
        print(f"Recebido: {result['name']} ({result['size']} bytes, SHA-256 conferido)")
    except (ConnectError,EOFError,KeyboardInterrupt) as exc:
        print(str(exc) or "Envio cancelado.",file=sys.stderr)
        raise SystemExit(1)


if __name__=="__main__":
    main()
