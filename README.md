<!--
Build and deployment references
- [Target selection](.cargo/config.toml#L8)
- [Raspberry Pi image assembly](scripts/pi.fish#L23)
-->

# SentinelOS on Arch Linux

Develop SentinelOS on Arch Linux. The kernel and chainloader target bare-metal AArch64, and the `sentinel-deploy` tool builds for the Linux host.

## Set up the toolchain

On a fresh Arch install, install the Rust toolchain manager and native linker prerequisites. [Arch Linux package for rustup](https://archlinux.org/packages/extra/x86_64/rustup/)

```sh
sudo pacman -Syu --needed gcc rustup
```

From the repository root, run `cargo --version`. Rustup reads `rust-toolchain.toml` to provision stable Rust, the bare-metal target, and LLVM tools for this checkout.

Install `cargo-binutils` for `cargo objcopy`, which converts the release kernel to a raw binary.

```sh
cargo install cargo-binutils --locked
rustup component add llvm-tools-preview
```

## Build and run

Run these commands from the repository root.

| Command | What it does |
| --- | --- |
| `cargo build` | Build the kernel and chainloader for bare-metal AArch64. |
| `cargo deploy-check` | Check the `sentinel-deploy` host tool. |
| `cargo deploy-build` | Build the host tool. |
| `cargo os-deploy` | Build and deploy SentinelOS over UART from an x86-64 Linux host. |

To boot the kernel in QEMU, install the AArch64 emulator and run `cargo os-run`. Press Ctrl+A, then X, to exit QEMU. [Arch Linux package for qemu-system-aarch64](https://archlinux.org/packages/extra/x86_64/qemu-system-aarch64/)

```sh
sudo pacman -S --needed qemu-system-aarch64
cargo os-run
```

## Deploy to a Raspberry Pi 3B+ over UART

### Install the chainloader on the SD card once

Install `fish` for the Pi script and `curl` to fetch the Raspberry Pi firmware. You can launch the script from Bash.

```sh
sudo pacman -S --needed fish curl
./scripts/pi.fish build --chainloader
```

The boot files, including the chainloader as `kernel8.img`, are assembled in `target/pi-chainloader-boot/`. Copy the directory contents to the root of the SD card's FAT boot partition, or run `./scripts/pi.fish deploy --chainloader` and select that partition. The script replaces matching boot files. Install `udisks2` if the script needs to mount the partition. Unmount the card and insert it in the Pi. The card can stay in the Pi for subsequent UART deployments.

### Connect the serial adapter

With the Pi powered off, connect the 3.3 V USB-to-TTL adapter as shown. Leave the adapter's power lead disconnected and power the Pi through its normal power input. [Raspberry Pi UART documentation](https://www.raspberrypi.com/documentation/computers/configuration.html#configure-uarts)

| Adapter lead | Raspberry Pi header |
| --- | --- |
| TX | Pin 10, GPIO 15 (RX) |
| RX | Pin 8, GPIO 14 (TX) |
| GND | Pin 6 (GND) |

Plug the adapter into your PC. The UART uses 115200 baud, eight data bits, no parity, one stop bit, and no flow control.

### Build, deploy, and open the console

```sh
cargo os-deploy
cargo os-deploy --port /dev/ttyUSB1 --monitor
cargo os-deploy --port /dev/ttyUSB1 --image target/sentinel-deploy/kernel8.img --timeout 30
```

By default, deployment builds the Raspberry Pi release kernel and writes the raw image to `target/sentinel-deploy/kernel8.img`. Use `--image` to deploy an existing raw image and skip the build. The default device is `/dev/ttyUSB0`, and `--timeout` sets the wait for each protocol response in seconds (default 10). The payload gets a separate write budget based on its size and the UART rate.

Power on or restart the Pi when the tool says it is waiting for the chainloader. After `BOOTING`, the chainloader is attempting to launch SentinelOS. With `--monitor`, the same connection displays kernel output and forwards keystrokes. Press Ctrl+] to exit the monitor. If you need a standalone serial console, install `picocom` and use `./scripts/pi.fish serial /dev/ttyUSB0`.

### Troubleshooting

- **Device missing**. Check `/dev/serial/by-id/` or look for `/dev/ttyUSB*` and `/dev/ttyACM*` after plugging in the adapter. Pass the device path using `--port`.
- **Permission denied**. Use `ls -l /dev/ttyUSB0` to check the device's group. On Arch Linux this is typically `uucp`. If the group is `uucp`, run `sudo usermod -aG uucp "$USER"`, then log out and back in.
- **Port in use**. Close other deployment processes and serial monitors such as `picocom` before retrying.
- **No `READY`**. The chainloader sends it once before waiting for the header. If that line went out before the host was listening, restart the Pi while the tool is waiting. If it still times out, check the SD card's boot files, the ground connection, and the TX/RX wiring.
- **Interrupted transfer**. Reconnect the adapter if needed, start deployment again, and restart the Pi once the tool is waiting. The chainloader needs a fresh boot to discard the partial transfer.
- **`BOOTING` with no console output**. Check the kernel on the Pi using `--monitor`. The acknowledgment marks the attempt to launch the kernel. Look for the SentinelOS startup output to confirm it ran.

To assemble files for booting the kernel directly from the SD card, use `./scripts/pi.fish build`. It writes to `target/pi-boot/`.

## Verify hardware information

Run the register and board-revision decoder tests on the host from the repository root.

~~~sh
mkdir -p target/hardware-tests
rustc --edition 2024 --crate-name sentinel_bitops --crate-type rlib \
  crates/sentinel-bitops/src/lib.rs --out-dir target/hardware-tests
rustc --edition 2024 --test apps/sentinel-os/src/arch/aarch64/cpuid.rs \
  --extern sentinel_bitops=target/hardware-tests/libsentinel_bitops.rlib -o target/hardware-tests/cpuid
target/hardware-tests/cpuid
rustc --edition 2024 --test apps/sentinel-os/src/platform/rpi3/revision.rs \
  --extern sentinel_bitops=target/hardware-tests/libsentinel_bitops.rlib -o target/hardware-tests/revision
target/hardware-tests/revision
~~~

Build both configurations with `cargo os-build` and `cargo os-pi`. Boot with `cargo os-run` and enter `cpu`, `board`, and `sensors`. On QEMU virt, expect CPU data from the emulated registers, configured board addresses, and an unavailable sensor message.

On a physical Pi 3B+, deploy with `cargo os-deploy --monitor` and run the same commands.

1. In `cpu`, check for a Cortex-A53, part `0xd03`, running at EL1. The architectural timer frequency is independent of the ARM core clock shown by `sensors`.
2. In `board`, check for Raspberry Pi 3 Model B+, BCM2837B0 and 1024 MiB installed RAM. A documented revision code is `0x00a020d3` for PCB revision 1.3. Check that the ARM and VideoCore memory ranges fit within RAM and that varying the firmware's memory split changes the regions while the installed capacity stays at 1024 MiB. Compare the board revision and serial with `/proc/cpuinfo` on Raspberry Pi OS. [Raspberry Pi revision codes](https://www.raspberrypi.com/documentation/computers/raspberry-pi.html#raspberry-pi-revision-codes)
3. In `sensors`, check that the measured clock, voltages and temperature look plausible for the running board. Raspberry Pi OS provides reference readings through `vcgencmd measure_temp`, `vcgencmd measure_clock arm`, `vcgencmd measure_volts core` and `vcgencmd get_throttled`. Clock, temperature, and voltage can vary with firmware settings and load. [Raspberry Pi firmware commands](https://github.com/raspberrypi/utils/blob/master/vcgencmd/vcgencmd.1)
4. Repeat `board` and `sensors`, then enter `uptime` to check that the shell continues accepting input. Optional readings may show as unavailable depending on firmware. Each mailbox request has a 100 ms polling budget. If a submitted request times out, the driver waits for its reply before reusing the buffer. Reboot the Pi if the firmware never acknowledges it. [VideoCore property protocol](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface)
