"""Exercise pi.fish with a temporary checkout and local stand-ins for external tools."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class PiScript(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.bin = self.root / "scripts"
        self.bin.mkdir()
        self.script = self.bin / "pi.fish"
        shutil.copy(ROOT / "scripts/pi.fish", self.script)
        config = Path("apps/sentinel-os/boot/rpi3/config.txt")
        (self.root / config).parent.mkdir(parents=True)
        shutil.copy(ROOT / config, self.root / config)
        self.stub("cargo", 'echo "$@" > "$PWD/build-args"')
        self.stub("llvm-objcopy", 'echo "$3" > "$4"')
        self.stub("curl", 'while [ "$1" != --output ]; do shift; done\necho "$3" > "$2"')
        self.stub("picocom", 'echo "$@"')
        self.stub("sudo", "exit 99")

    def stub(self, name, body):
        path = self.bin / name
        path.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
        path.chmod(0o755)

    def invoke(self, *args, code=0):
        result = subprocess.run(
            ["fish", "--no-config", self.script, *args], cwd=self.root,
            env={**os.environ, "PATH": f'{self.bin}:{os.environ["PATH"]}'},
            capture_output=True, text=True, timeout=10, stdin=subprocess.DEVNULL,
        )
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        self.assertFalse(list(self.root.glob("target/.pi-boot.*")))
        self.assertFalse(list(self.root.glob("target/*/.sentinel-boot.*")))
        return result.stdout + result.stderr

    def test_argument_validation_and_serial_settings(self):
        self.assertIn("Usage:", self.invoke("--help"))
        for args in [("invalid",), ("build", "extra"), ("serial", "a", "b")]:
            self.assertIn("Usage:", self.invoke(*args, code=1))
        self.assertIn("No serial device", self.invoke("serial", "missing", code=1))
        self.assertIn("--baud 115200 --databits 8 --parity n --stopbits 1 --flow n /dev/null",
                      self.invoke("serial", "/dev/null"))

    def test_both_bundles(self):
        for name, package, args in [("pi-boot", "sentinel-os", []),
                                    ("pi-chainloader-boot", "sentinel-chainloader", ["--chainloader"])]:
            self.invoke("build", *args)
            flags = (self.root / "build-args").read_text()
            self.assertIn(f"--release -p {package}", flags)
            self.assertEqual("--no-default-features --features rpi3" in flags, not args)
            output = self.root / "target" / name
            self.assertTrue((output / "kernel8.img").read_text().strip().endswith("/" + package))
            for file in ["config.txt", "bootcode.bin", "fixup.dat", "start.elf",
                         "bcm2710-rpi-3-b-plus.dtb", "overlays/disable-bt.dtbo"]:
                self.assertTrue((output / file).stat().st_size)

    def test_failed_download_leaves_previous_bundle_intact(self):
        self.invoke("build")
        image = self.root / "target/pi-boot/kernel8.img"
        image.write_text("old")
        self.stub("curl", "exit 1")
        self.assertIn("Could not download", self.invoke("build", code=1))
        self.assertEqual(image.read_text(), "old")

    def test_refuses_symlinks_before_replacing_files(self):
        output = self.root / "target/pi-boot"
        output.mkdir(parents=True)
        old = output / "bootcode.bin"
        old.write_text("old")
        (output / "kernel8.img").symlink_to(old)
        self.assertIn("Cannot replace", self.invoke("build", code=1))
        self.assertEqual(old.read_text(), "old")


if __name__ == "__main__":
    unittest.main(verbosity=2)
