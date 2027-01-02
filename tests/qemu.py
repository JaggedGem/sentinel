"""Exercise both firmware boot paths over QEMU's serial console."""

import json
import os
from pathlib import Path
import re
import select
import subprocess
import tempfile
import time
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]
CONFIG = tomllib.loads((ROOT / ".cargo/config.toml").read_text())
TARGET = CONFIG["build"]["target"]
PROMPT = b"sentinel> "


def cargo(*args):
    return subprocess.check_output(["cargo", *args], cwd=ROOT)


class Boot(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        directory = tempfile.TemporaryDirectory()
        cls.addClassCleanup(directory.cleanup)
        cls.loader = Path(directory.name) / "loader.img"
        cls.pi = Path(directory.name) / "kernel.img"
        for package, image in [("sentinel-chainloader", cls.loader), ("sentinel-os", cls.pi)]:
            features = ["--no-default-features", "--features", "rpi3"] if image == cls.pi else []
            cargo("objcopy", "-p", package, "--release", *features, "--", "-O", "binary", image)
        artifacts = cargo("build", "-p", "sentinel-os", "--message-format=json")
        cls.kernel, = [obj["executable"] for obj in map(json.loads, artifacts.splitlines())
                       if obj.get("executable") and obj["target"]["name"] == "sentinel-os"]

    def boot(self, pi=False):
        if pi:
            args = ["qemu-system-aarch64", "-M", "raspi3b", "-display", "none",
                    "-serial", "stdio", "-kernel", self.loader]
        else:
            args = [*CONFIG["target"][TARGET]["runner"], self.kernel]
        self.vm = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(self.stop)
        self.buffer = b""
        os.set_blocking(self.vm.stdin.fileno(), False)

    def stop(self):
        self.vm.kill()
        self.vm.communicate(timeout=5)

    def expect(self, marker=PROMPT):
        deadline = time.monotonic() + 10
        while marker not in self.buffer:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([self.vm.stdout], [], [], remaining)[0]:
                self.fail(f"Timeout waiting for {marker!r} after {self.buffer!r}")
            data = os.read(self.vm.stdout.fileno(), 4096)
            self.assertTrue(data, f"QEMU exited after {self.buffer!r}")
            self.buffer += data
        result, _, self.buffer = self.buffer.partition(marker)
        return result

    def send(self, data):
        deadline = time.monotonic() + 10
        view = memoryview(data)
        while view:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([], [self.vm.stdin], [], remaining)[1]:
                self.fail(f"Timeout sending {len(view)} remaining bytes")
            view = view[os.write(self.vm.stdin.fileno(), view):]

    def command(self, text, expected=b""):
        self.send(text + b"\r")
        output = self.expect()
        if expected:
            self.assertIn(expected, output)
        else:
            self.assertEqual(output.strip(), text.strip())
        self.assertNotIn(b"PANIC", output)
        return output

    def test_virt(self):
        self.boot()
        boot = self.expect()
        self.assertIn(b"\r\nSystem\r\n", boot)
        self.assertRegex(boot, rb"(?m)^  Platform +QEMU virt\r$")
        self.assertRegex(boot, rb"(?m)^  CPU +Cortex-A53 \(AArch64, EL1\)\r$")
        self.assertRegex(boot, rb"(?m)^  Serial console +PL011 at 0x09000000, 115200 baud\r$")
        memory = re.search(
            rb"Physical memory \(4 KiB pages\)\r\n"
            rb"  Total +128 MiB \((\d+) frames\)\r\n"
            rb"  Free +[^\r\n]+ \((\d+) frames\)\r\n"
            rb"  Allocated +[^\r\n]+ \((\d+) frames\)\r\n"
            rb"  Reserved +[^\r\n]+ \((\d+) frames\)\r\n",
            boot,
        )
        self.assertIsNotNone(memory, boot)
        total, free, allocated, reserved = map(int, memory.groups())
        self.assertEqual(total, free + allocated + reserved)
        self.assertGreaterEqual(allocated, 256)
        self.assertRegex(boot, rb"Kernel heap\r\n  Capacity +1 MiB\r\n")
        self.assertIn(b"Shell ready. Type 'help' for commands.", boot)
        help_output = self.command(b"help", b"sleep <millis>")
        self.assertNotIn(b"watchdog", help_output)
        self.assertIn(b"heap [test]", help_output)
        self.command(b"cpu", b"Processor: Cortex-A53")
        self.command(b"board", b"Configured PL011 UART: 0x09000000")
        self.command(b"sensors", b"unavailable on QEMU virt")
        self.command(b"platform", b"Power management: PSCI v")
        self.command(b"uart", b"0 dropped, 0 invalid, 0 overrun events")
        heap = self.command(b"heap", b"External fragmentation 0.0%")
        for label, value in [(b"Capacity", b"1 MiB"), (b"Allocated", b"0 B"),
                             (b"Available", b"1 MiB"), (b"Largest free block", b"1 MiB"),
                             (b"Free blocks", b"1")]:
            self.assertRegex(heap, rb"(?m)^  " + label + rb" +" + value + rb"\r$")
        self.command(b"heap bogus", b"Invalid argument: heap subcommand")
        self.command(b"heap test extra", b"Unexpected argument")
        for _ in range(2):
            self.command(b"heap test", b"Heap self-test passed")
            self.assertEqual(self.command(b"heap", b"Kernel heap"), heap)
        self.command(b"uptime", b"Uptime: ")
        self.command(b"  ")
        self.command(b"helx\x08p", b"Commands")
        self.command(b"bad", b"was not found")
        self.command(b"help extra", b"Unexpected argument")
        self.command(b"sleep", b"Missing argument: duration")
        self.command(b"sleep x", b"Invalid argument: duration")
        for cmd in [b"sleep", b"shutdown", b"reboot"]:
            self.command(cmd + b" 60001", b"Argument out of range: duration")
        self.command(b"sleep 5")
        self.send(b"reboot 1\r")
        self.assertIn(b"SentinelOS", self.expect())
        self.send(b"shutdown\r")
        self.assertEqual(self.vm.wait(timeout=10), 0)

    def test_fault(self):
        self.boot()
        self.expect()
        self.send(b"fault\r")
        report = self.expect(b"Kernel halted.")
        self.assertIn(b"Kind:   Synchronous", report)
        self.assertIn(b"Class: Breakpoint instruction", report)

    def test_pi_chainload(self):
        self.boot(pi=True)
        self.expect(b"READY\r\n")
        for size in [0, 0x02000000]:
            self.send(size.to_bytes(8, "little"))
            self.assertEqual(self.expect(b"READY\r\n"), b"ERROR\r\n")
        image = self.pi.read_bytes()
        self.send(len(image).to_bytes(8, "little"))
        self.expect(b"OK\r\n")
        self.send(image)
        self.expect(b"BOOTING\r\n")
        self.assertRegex(self.expect(), rb"(?m)^  Platform +Raspberry Pi 3B\+\r$")
        self.command(b"help", b"Watchdog subcommands")
        self.command(b"watchdog bogus", b"Invalid argument: watchdog subcommand")
        self.command(b"watchdog timeout 4999", b"Argument out of range: millis")
        self.command(b"watchdog disable")
        self.command(b"watchdog timeout 5000")
        self.command(b"watchdog", b"Configured timeout: 5000 ms")
        self.command(b"watchdog enable")
        self.command(b"watchdog feed")
        self.command(b"watchdog status", b"Status:")
        self.command(b"board", b"Board revision code:")
        self.command(b"sensors", b"SoC temperature:")
        heap = self.command(b"heap", b"External fragmentation 0.0%")
        self.command(b"heap test", b"Heap self-test passed")
        self.assertEqual(self.command(b"heap", b"Kernel heap"), heap)
        self.command(b"sleep 5")
        self.command(b"uptime", b"Uptime: ")


if __name__ == "__main__":
    unittest.main(verbosity=2)
