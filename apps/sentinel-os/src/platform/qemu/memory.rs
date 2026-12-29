use crate::memory::{
  address::{MemoryAddress, PhysAddr},
  layout::KernelLayout,
  map::{MemoryMap, MemoryMapBuilder, MemoryMapError, ReservationKind},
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

pub fn memory_map(layout: &KernelLayout) -> Result<MemoryMap, MemoryMapError> {
  let ram = ram_region();
  let boot_region =
    MemoryRegion::new(ram.start(), layout.image().start()).expect("Invalid boot region");

  let mut builder = MemoryMapBuilder::new(ram);
  builder.reserve(boot_region, ReservationKind::Boot)?;
  builder.reserve(layout.image(), ReservationKind::Kernel)?;

  Ok(builder.finalize())
}
