#![no_std]

pub const PAGE_SIZE: usize = 4096;
pub const KERNEL_LOAD_ADDRESS: usize = 0x80000;
pub const QEMU_RAM_BASE: usize = 0x4000_0000;
pub const CHAINLOADER_ADDRESS: usize = 0x0200_0000;
