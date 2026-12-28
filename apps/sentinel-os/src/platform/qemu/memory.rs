#![allow(dead_code)]

use crate::memory::{
  address::{MemoryAddress, PhysAddr},
  region::MemoryRegion,
};

const RAM_BASE: u64 = 0x4000_0000;
// 128 MiB in bytes
const RAM_SIZE: u64 = 128 * 1024 * 1024;

// gets the fixed ram region allocated by qemu.
// it will panic if invalid parameters are passed
pub fn ram_region() -> MemoryRegion {
  MemoryRegion::from_size(PhysAddr::new(RAM_BASE), RAM_SIZE).expect("Invalid RAM region")
}
