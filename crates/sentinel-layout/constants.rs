//! Physical byte addresses shared by the linker and deployment size checks. On QEMU the
//! kernel load address is relative to the start of RAM.
//!
//! References
//! - [QEMU memory map](https://github.com/qemu/qemu/blob/v9.2.0/hw/arm/virt.c#L159-L221)
//! - [Pi firmware load address](../../apps/sentinel-os/boot/rpi3/config.txt#L9)

#![no_std]

pub const PAGE_SIZE: usize = 4096;
pub const KERNEL_LOAD_ADDRESS: usize = 0x80000;
pub const QEMU_RAM_BASE: usize = 0x4000_0000;
pub const CHAINLOADER_ADDRESS: usize = 0x0200_0000;
