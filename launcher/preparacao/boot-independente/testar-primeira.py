import importlib.util
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import unittest

ui = Path(__file__).with_name("primeira-inicializacao.py")
spec = importlib.util.spec_from_file_location("primeira", ui)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class Primeira(unittest.TestCase):
    def test_firmware_e_armazenamento(self):
        self.assertEqual(m.escolher(True, False, False, False), "aguardando")
        self.assertEqual(m.escolher(True, True, True, True), "preparando")
        self.assertEqual(m.escolher(False, True, True, True), "pronto")
        self.assertEqual(m.escolher(False, True, True, False), "erro")
        self.assertEqual(m.escolher(False, False, False, True), "erro")

    def test_mountinfo(self):
        rw = "17 1 179:3 / /roms rw,noatime - exfat /dev/mmcblk0p3 rw,uid=1000"
        self.assertTrue(m.raizes_exfat(rw))
        for bad in (rw.replace("/roms", "/roms2"), rw.replace("exfat", "ext4"),
                    rw.replace("rw", "ro", 1), rw.replace("rw,uid", "ro,uid"), "incompleto"):
            self.assertFalse(m.raizes_exfat(bad), bad)

    def test_previa_pty(self):
        for phase, strings in ((p, data[:2]) for p, data in m.FASES.items()):
            with self.subTest(phase=phase):
                master, slave = pty.openpty()
                try:
                    with subprocess.Popen([sys.executable, ui, "--demo", phase],
                                          stdin=slave, stdout=slave, stderr=slave,
                                          env={**os.environ, "PYTHONIOENCODING": "utf-8"}) as child:
                        self.assertEqual(child.wait(2), 0)
                        self.assertTrue(select.select([master], [], [], 1)[0])
                        screen = os.read(master, 4096).decode()
                        for msg in ("FELIVIUM OS", "sem alterações no cartão", *strings):
                            self.assertIn(msg, screen)
                        self.assertNotIn("%", screen)
                finally:
                    os.close(master)
                    os.close(slave)

if __name__ == "__main__":
    unittest.main()
