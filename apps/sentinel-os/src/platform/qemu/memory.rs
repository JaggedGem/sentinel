#![allow(dead_code)]

use crate::memory::{
  address::{MemoryAddress, PhysAddr},
  region::MemoryRegion,
};

use super::RAM_BASE;

// 128 MiB in bytes
const RAM_SIZE: u64 = 128 * 1024 * 1024;

// gets the fixed ram region allocated by qemu.
// it will panic if invalid parameters are passed
pub fn ram_region() -> MemoryRegion {
  MemoryRegion::from_size(PhysAddr::new(RAM_BASE as u64), RAM_SIZE).expect("Invalid RAM region")
}
