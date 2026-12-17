"""GUI fixture: no connection and no real user files."""
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import hashlib
import sys
import time
import tkinter as tk
import unittest

# Allow the GUI to load independently of the shipped network module.
sys.modules.setdefault("connect_client", SimpleNamespace())
import connect_gui

class Client:
    def __init__(self):
        self.status = "pending"
        self.confirmed = False
        self.ports = []
    def begin_pair(self, host, port):
        self.ports.append((host, port))
        return SimpleNamespace(code="0011 2233 4455 6677")
    def confirm_code(self, pair):
        assert pair.code == "0011 2233 4455 6677"
        self.confirmed = True
    def pair_status(self, pair):
        return self.status
    def send_file(self, pair, path, progress):
        assert self.confirmed and self.status == "approved"
        data = path.read_bytes()
        progress(len(data), len(data))
        return dict(name=path.name, size=len(data), sha256=hashlib.sha256(data).hexdigest())

class GuiTest(unittest.TestCase):
    def setUp(self):
        self.root = tk.Tk()
        self.root.withdraw()
        self.client = Client()
        connect_gui.POLL_DELAY = .02
        self.app = connect_gui.ConnectApp(self.root, self.client)

    def tearDown(self):
        self.app.close()

    def pump(self, predicate, span=2):
        end = time.monotonic() + span
        while time.monotonic() < end:
            self.root.update()
            if predicate():
                return True
            time.sleep(.01)
        return False

    def start_pair(self):
        self.app.host.set("192.0.2.12")
        self.app.connect_button.invoke()
        self.assertTrue(self.pump(lambda: str(self.app.confirm_button["state"]) == "normal"))
        self.assertEqual(self.client.ports[-1], ("192.0.2.12", 8743))
        self.assertEqual(self.app.code["text"], "0011 2233 4455 6677")

    def test_malicious_early_approved_needs_pc_confirmation(self):
        self.client.status = "approved"
        self.start_pair()
        self.assertFalse(self.pump(lambda: self.app.state == "approved", .13))
        self.assertEqual(str(self.app.choose_button["state"]), "disabled")
        self.app.confirm_button.invoke()
        self.assertTrue(self.pump(lambda: self.app.state == "approved"))
        with TemporaryDirectory() as tmp:
            fixture = Path(tmp) / "exemplo.txt"
            fixture.write_bytes(b"test")
            self.app.set_path(fixture)
            self.app.send_button.invoke()
            self.assertTrue(self.pump(lambda: "Envio verificado" in self.app.status["text"]))
            self.assertIn("Felivium → Recebidos", self.app.status["text"])
            self.assertEqual(float(self.app.progress["value"]), 100)
            self.assertEqual(str(self.app.send_button["state"]), "disabled")
            self.assertIsNone(self.app.pair)

    def test_confirmation_here_is_not_enough_and_rejected_clears_code(self):
        self.start_pair()
        self.app.confirm_button.invoke()
        self.assertFalse(self.pump(lambda: self.app.state == "approved", .13))
        self.client.status = "rejected"
        self.assertTrue(self.pump(lambda: self.app.state == "idle"))
        self.assertEqual(self.app.code["text"], "")
        self.assertIn("recusado", self.app.status["text"])

    def test_editing_address_disarms_approved_pair(self):
        self.client.status = "approved"
        self.start_pair()
        self.app.confirm_button.invoke()
        self.assertTrue(self.pump(lambda: self.app.state == "approved"))
        self.app.host.set("192.0.2.13")
        self.assertEqual(self.app.state, "idle")
        self.assertEqual(self.app.code["text"], "")
        self.assertIsNone(self.app.pair)
        self.assertEqual(str(self.app.choose_button["state"]), "disabled")

    def test_cancel_and_ignore_stale_approval(self):
        self.start_pair()
        old = self.app.generation
        self.app.connect_button.invoke()
        self.app.events.put((old, "approved", object()))
        self.assertFalse(self.pump(lambda: self.app.state == "approved", .13))
        self.assertEqual(self.app.code["text"], "")
        self.assertIsNone(self.app.pair)

if __name__ == "__main__":
    unittest.main()
