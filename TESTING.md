# Testing SentinelOS

Run commands from the repository root on x86-64 Linux. Start with the [Rust setup](README.md#set-up-the-toolchain). The host tests need a native linker, working Linux pseudo-terminals (`/dev/pts`), and the workspace Rust toolchain. They use temporary files and simulated devices. No Pi, USB adapter, root access, or SD card is required.

The host tests use relative symlinks `tests/os-src` and `tests/loader-src` so Rust Analyzer resolves the shared firmware modules inside the test package. Keep symlinks enabled when checking out the repository.

## Run the Rust suite

Install nextest once and run the workspace alias.

```sh
cargo install cargo-nextest --locked
cargo host-test
```

Run the [abort decoder tests](tests/abort.rs) independently with `cargo test -p sentinel-tests --target host-tuple --test abort`. They use synthetic exception contexts to check fault codes, access types and FAR validity.

The alias runs `cargo nextest run --workspace --target host-tuple`. The workspace defaults to the two firmware binaries, which have no Rust test harness. Cargo also defaults to bare-metal AArch64. Both flags matter. A bare `cargo test` will miss the host suite.

With a Fish function that forwards `cargo test` to `command cargo nextest run $argv[2..]`, these commands work unchanged.

```fish
cargo test --workspace --target host-tuple
cargo test --workspace --target host-tuple -E 'test(mmu)'
cargo test --target host-tuple -p sentinel-deploy
```

Use `cargo host-test -E 'test(mmu)'` in any shell. To use Cargo's built-in runner in Fish, bypass the wrapper with `command cargo test --workspace --target host-tuple`. Nextest runs ordinary Rust tests. Compile-failure cases for bit masks invoke rustc directly so nextest exercises them too.

For bare `cargo test` in Fish, the following optional wrapper adds the flags only at the SentinelOS workspace root. It preserves explicit target and package selections through the original nextest branch when arguments are present.

```fish
function cargo --wraps cargo
    if test "$argv[1]" = test
        if test (count $argv) -eq 1; and test -f apps/sentinel-os/Cargo.toml; and test -f tests/firmware.rs
            command cargo host-test
        else
            command cargo nextest run $argv[2..]
        end
    else
        command cargo $argv
    end
end
```

## Checks before submitting

Run formatting, host tests, and both firmware builds. Run the release suite for changes involving overflow, unsafe code, memory layout, or optimizations.

```sh
cargo fmt --all --check
cargo clippy --workspace --target host-tuple --tests -- -D warnings
cargo host-test
cargo host-test --release
cargo build
cargo os-pi
```

The kernel features `qemu-virt` and `rpi3` are mutually exclusive. Build each separately. The host harness uses the QEMU alarm path by default. Run `cargo nextest run -p sentinel-tests --target host-tuple --no-default-features` to check alarm behavior without the GIC.

### Firmware and script checks

Use Python 3.11 or newer. Both scripts use the standard library.

```sh
python3 tests/qemu.py
python3 tests/pi_script.py
```

- Run the QEMU suite for firmware, boot protocol, linker, and shell changes. It needs `qemu-system-aarch64` with `virt` and `raspi3b`, `cargo-binutils`, and `llvm-tools-preview`. It builds firmware, drives the shell, checks the breakpoint report, reboots and shuts down the virtual machine, and sends invalid headers followed by a real kernel through the relocated Pi chainloader.
- Run the packaging suite for changes to `scripts/pi.fish` or boot files. It needs Fish, GNU coreutils and `flock`. It copies the script into a temporary checkout, substitutes the external tools, and checks argument handling, both boot bundles, failed downloads, and symlink rejection. It never selects or mounts a drive.
- For hardware changes, record the board model and the [physical checks](README.md#verify-hardware-information) performed. Include UART transfer, interrupt delivery, GPIO, cache maintenance, sensor readings and watchdog reset behavior as relevant. QEMU and host substitutes cannot verify electrical behavior, real VideoCore firmware, SD installation or physical resets. State any skipped checks and why.

## Repository rules

1. Keep test bodies, fixtures and mocks in dedicated files. Put public API and executable tests in the package's `tests/` directory. For private code use a sibling `tests.rs` or `<module>/tests.rs` with only `#[cfg(test)] mod tests;` in the parent. Keep production visibility narrow.
2. Put portable firmware tests in `tests/test_<area>.rs` and register them in [firmware.rs](tests/firmware.rs). Compile the actual source modules. Substitute privileged CPU operations, time, register access and external replies at the device boundary in [machine.rs](tests/machine.rs). Keep host dependencies under `[dev-dependencies]`.
3. Add tests with new behavior and a regression case for each bug fix. Exercise valid inputs, boundaries, invalid inputs, error propagation, and state after failure. For binary protocols and register fields, check exact bytes or masks against independent expectations. Prefer `pretty_assertions::assert_eq` for readable diffs and `matches!` for error variants.
4. Keep tests independent of order, wall-clock delays, network access and personal devices. Use temporary directories, pseudo-terminals and bounded waits. The firmware assumes one core. Serialize tests sharing a kernel static such as the UART receive queue or board mailbox, even when nextest normally isolates processes.
5. Use static pools for mapper tests. The kernel stores identity-mapped table addresses in a 32-bit physical window. [The test linker setting](tests/build.rs) keeps those statics below 4 GiB on x86-64 Linux and applies only to the firmware test executable.
6. Keep destructive operations out of automated tests. Only run deployment, reset and power checks against explicitly selected physical hardware. Update this guide when test prerequisites, commands or coverage boundaries change.
