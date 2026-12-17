import os, subprocess, sys, tempfile, unittest
from pathlib import Path
p = Path(__file__).parent
ASSETS = ("felivium-launcher", "felivium-boot-ui", "supervisor.sh", "abrir-recuperacao.sh",
          "recuperacao.py", "iniciar-com-limite.py", "energia-recuperacao.sh", "primeira-inicializacao.py", "abrir-preparo.sh")
# Fixture reproduz a composição de interesse sem depender de arquivos locais do usuário.
original_unit=b"[Service]\nExecStart=/usr/bin/emulationstation/emulationstation.sh\n"
first_unit=b"[Service]\nExecStart=/boot/firstboot.sh\n"
volume_unit=b"[Unit]\nAfter=emulationstation.service\n[Service]\nExecStart=/usr/local/bin/boot_volume.sh\n[Install]\nWantedBy=emulationstation.service\n"
class Offline(unittest.TestCase):
    def test_entrypoint(self):
        with tempfile.TemporaryDirectory() as w:
            root, bundle = Path(w)/"offline", Path(w)/"pacote"
            bundle.mkdir()
            system=root/"etc/systemd/system"
            wants=system/"multi-user.target.wants"
            wants.mkdir(parents=True)
            original=original_unit
            first=first_unit
            (system/"emulationstation.service").write_bytes(original)
            (system/"firstboot.service").write_bytes(first)
            volume=volume_unit
            (system/"boot_volume.service").write_bytes(volume)
            (wants/"emulationstation.service").symlink_to("../emulationstation.service")
            (wants/"firstboot.service").symlink_to("../firstboot.service")
            (bundle/"felivium.service").write_bytes((p/"felivium.service").read_bytes())
            for a in ASSETS[2:]:
                (bundle/a).write_text("#!/bin/sh\nexit 0\n")
            cli = [sys.executable, str(p/"preparar_boot_independente.py"),
                   "--rootfs-offline", str(root), "--pacote-local-validado", str(bundle),
                   "--confirmar-copia-descartavel"]
            self.assertEqual(subprocess.run(cli,capture_output=True).returncode,2)
            self.assertEqual((system/"emulationstation.service").read_bytes(),original)
            self.assertFalse((root/"opt").exists())
            for a in ASSETS[:2]:
                (bundle/a).write_bytes(b"\x7fELF\x02\x01"+b"\0"*12+b"\xb7\x00")
            cmd=subprocess.run(cli,capture_output=True)
            self.assertEqual(cmd.returncode,0,cmd.stderr)
            self.assertEqual(os.readlink(system/"emulationstation.service"),"/dev/null")
            self.assertEqual(os.readlink(wants/"felivium.service"),"../felivium.service")
            self.assertFalse((wants/"emulationstation.service").is_symlink())
            self.assertEqual((system/"firstboot.service").read_bytes(),first)
            self.assertIn("After=felivium.service", (system/"boot_volume.service").read_text())
            self.assertEqual((root/"var/backups/felivium-boot-offline/boot_volume.service").read_bytes(),volume)
            self.assertEqual((root/"var/backups/felivium-boot-offline/emulationstation.service").read_bytes(),original)
            self.assertTrue(os.access(root/"opt/felivium/supervisor.sh",os.X_OK))
            self.assertEqual(subprocess.run(cli,capture_output=True).returncode,2)
            cli[3]="/"
            self.assertEqual(subprocess.run(cli,capture_output=True).returncode,2)
if __name__=="__main__": unittest.main()
