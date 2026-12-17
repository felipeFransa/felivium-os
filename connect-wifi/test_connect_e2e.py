"""Real TLS loopback integration, no LAN and no console access."""
import base64
import hashlib
import json
from pathlib import Path
import select
import socket
import subprocess
import sys
import tempfile
import time
import unittest

import connect_client as c

RECEIVER=Path(sys.argv.pop(1)) if len(sys.argv)>1 else Path(__file__).resolve().parents[1] / "launcher/assets/felivium-receber.py"
DEADLINE=8


class Transfer(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix="teste-connect-")
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.inbox=self.root/"recebidos"
        self.inbox.mkdir(mode=0o700)
        with socket.socket() as s:
            s.bind(("127.0.0.1",0))
            self.port=s.getsockname()[1]
        self.proc=subprocess.Popen([sys.executable,"-I",str(RECEIVER),"--test-loopback",
            "--ip","127.0.0.1","--port",str(self.port),"--inbox",str(self.inbox)],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        self.addCleanup(self.stop_server)
        self.evt("ready")

    def stop_server(self):
        if self.proc.poll() is None:
            try: self.send("stop")
            except (BrokenPipeError,OSError): pass
            try: self.proc.wait(4)
            except subprocess.TimeoutExpired:
                self.proc.terminate()
                self.proc.wait(3)
        for pipe in (self.proc.stdin,self.proc.stdout,self.proc.stderr):
            pipe.close()

    def send(self,signal):
        self.proc.stdin.write((signal+"\n").encode())
        self.proc.stdin.flush()

    def evt(self,name):
        stop=time.monotonic()+DEADLINE
        while time.monotonic()<stop:
            readable=select.select([self.proc.stdout],[],[],max(0,stop-time.monotonic()))[0]
            if not readable:
                continue
            row=self.proc.stdout.readline()
            if not row:
                msg=self.proc.stderr.read().decode(errors="replace")
                self.fail(f"Receptor terminou antes de {name}: {msg}")
            data=json.loads(row)
            if data.get("event")==name: return data
        self.fail(f"Evento {name} não chegou a tempo.")

    def approved(self):
        pair=c.begin_pair("127.0.0.1",self.port,test_loopback=True)
        evt=self.evt("pair")
        self.assertEqual(evt["code"],pair.code)
        self.assertEqual(c.pair_status(pair),"pending")
        self.send("approve "+pair.code)
        stop=time.monotonic()+3
        while c.pair_status(pair)!="approved":
            self.assertLess(time.monotonic(),stop)
            time.sleep(0.1)
        return pair

    def test_receipt_no_overwrite_and_approval(self):
        path=self.root/"Ação azul.zip"
        payload=b"Felivium Connect\n"*1_100_000 # arquivo de teste, não ROM
        path.write_bytes(payload)
        pair=self.approved()
        with self.assertRaises(c.ConnectError):
            c.send_file(pair,path)
        self.assertFalse(list(self.inbox.rglob(path.name)))
        c.confirm_code(pair)
        progress=[]
        result=c.send_file(pair,path,lambda done,total:progress.append((done,total)))
        self.assertEqual(result["sha256"],hashlib.sha256(payload).hexdigest())
        self.assertEqual(progress[0],(0,len(payload)))
        self.assertEqual(progress[-1],(len(payload),len(payload)))
        self.assertEqual(len(found:=list(self.inbox.rglob(path.name))),1)
        self.assertEqual(found[0].read_bytes(),payload)
        path.write_bytes(b"tentativa sem sobrescrever")
        try:
            c.send_file(pair,path)
        except c.ConnectError:
            pass
        # Either the second use is refused or a distinct new folder gets it.
        self.assertEqual(found[0].read_bytes(),payload)

    def test_fingerprint_change_rejected(self):
        pair=self.approved()
        pair.fingerprint=b"\0"*32
        with self.assertRaisesRegex(c.ConnectError,"identidade"):
            c.pair_status(pair)

    def test_rejected_pair_cannot_upload(self):
        path=self.root/"bloqueado.gba"
        path.write_bytes(b"teste")
        pair=c.begin_pair("127.0.0.1",self.port,test_loopback=True)
        self.evt("pair")
        self.send("reject "+pair.code)
        c.confirm_code(pair)
        stop=time.monotonic()+3
        while c.pair_status(pair)!="rejected":
            self.assertLess(time.monotonic(),stop)
            time.sleep(0.1)
        with self.assertRaises(c.ConnectError):
            c.send_file(pair,path)
        self.assertFalse(list(self.inbox.rglob(path.name)))

    def test_bad_digest_upload_is_not_committed(self):
        pair=self.approved()
        conn=c._paired(pair)
        try:
            conn.request("POST","/v1/upload",body=b"abc",headers={
                "Authorization":"Bearer "+pair.token,
                "X-Felivium-Name":base64.urlsafe_b64encode(b"falso.gba").decode().rstrip("="),
                "X-Felivium-SHA256":"0"*64,
                "Connection":"close",
            })
            self.assertGreaterEqual(conn.getresponse().status,400)
        finally:
            conn.close()
        self.assertFalse(list(self.inbox.rglob("falso.gba")))


if __name__=="__main__":
    unittest.main()
