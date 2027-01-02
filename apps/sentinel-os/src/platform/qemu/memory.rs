//! Reserve the boot area below the kernel for the device tree. The configured RAM size must
//! match the emulator memory argument.
//!
//! References
//! - [QEMU runner memory size](../../../../../.cargo/config.toml#L20)
//! - [Bare-metal memory layout](https://www.qemu.org/docs/master/system/arm/virt.html#hardware-configuration-information-for-bare-metal-programming)

use crate::{
  memory::{
    self,
    address::{MemoryAddress, PhysAddr},
    layout::KernelLayout,
    map::{MemoryMap, MemoryMapBuilder, MemoryMapError, ReservationKind},
    region::MemoryRegion,
  },
  platform::mmio,
};

use super::RAM_BASE;

// 128 MiB in bytes
const RAM_SIZE: u64 = 128 * 1024 * 1024;

/// Return the fixed physical RAM window configured by the QEMU runner.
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

/// Pages containing the registers accessed by the QEMU drivers.
pub fn mmio_regions() -> impl Iterator<Item = MemoryRegion> {
  [mmio::GICD_BASE, mmio::GICC_BASE, mmio::UART_BASE]
    .into_iter()
    .map(|base| {
      MemoryRegion::from_size(PhysAddr::new(base as u64), memory::PAGE_SIZE as u64)
        .expect("Invalid MMIO page")
    })
}
