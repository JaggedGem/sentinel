//! Use the Arm share of random-access memory (RAM) reported by firmware. The installed
//! capacity also includes memory reserved for VideoCore.
//!
//! References
//! - [Get ARM memory tag](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#get-arm-memory)
//! - [Kernel section bounds](../../memory/layout.rs#L34)

use core::fmt;

use crate::{
  firmware::rpi_property::PropertyError,
  memory::{
    self,
    address::{MemoryAddress, PhysAddr},
    layout::KernelLayout,
    map::{MemoryMap, MemoryMapBuilder, MemoryMapError, ReservationKind},
    region::{MemoryRegion, RangeError},
  },
  platform::{hardware, mmio},
  time::Clock,
};

pub enum MemoryError {
  Firmware(PropertyError),
  InvalidRegion(RangeError),
  OutsideRamBounds,
  MemoryMap(MemoryMapError),
}

impl fmt::Debug for MemoryError {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Firmware(error) => formatter.debug_tuple("Firmware").field(error).finish(),
      Self::InvalidRegion(error) => formatter.debug_tuple("InvalidRegion").field(error).finish(),
      Self::OutsideRamBounds => formatter.write_str("OutsideRamBounds"),
      Self::MemoryMap(error) => formatter.debug_tuple("MemoryMap").field(error).finish(),
    }
  }
}

impl From<PropertyError> for MemoryError {
  fn from(value: PropertyError) -> Self {
    Self::Firmware(value)
  }
}

impl From<memory::region::RangeError> for MemoryError {
  fn from(value: memory::region::RangeError) -> Self {
    Self::InvalidRegion(value)
  }
}

impl From<MemoryMapError> for MemoryError {
  fn from(value: MemoryMapError) -> Self {
    Self::MemoryMap(value)
  }
}

pub fn ram_region(clock: &Clock) -> Result<MemoryRegion, MemoryError> {
  let ram_meta = hardware::get_arm_memory(clock)?;
  let base = PhysAddr::new(ram_meta.base as u64);

  let region = MemoryRegion::from_size(base, ram_meta.size_bytes as u64)?;
  let peripheral_base = PhysAddr::new(mmio::PERIPHERAL_BASE as u64);

  if region.end() > peripheral_base {
    return Err(MemoryError::OutsideRamBounds);
  }

  Ok(region)
}

pub fn memory_map(layout: &KernelLayout, clock: &Clock) -> Result<MemoryMap, MemoryError> {
  let ram = ram_region(clock)?;
  let boot_region =
    MemoryRegion::new(ram.start(), layout.image().start()).expect("Invalid boot region");

  let mut builder = MemoryMapBuilder::new(ram);
  builder.reserve(boot_region, ReservationKind::Boot)?;
  builder.reserve(layout.image(), ReservationKind::Kernel)?;

  Ok(builder.finalize())
}

/// Pages containing the registers accessed by the Pi drivers.
pub fn mmio_regions() -> impl Iterator<Item = MemoryRegion> {
  [
    mmio::SYSTEM_TIMER_BASE,
    mmio::IRQ_BASE, // The mailbox shares this page.
    mmio::PM_BASE,
    mmio::GPIO_BASE,
    mmio::UART_BASE,
    mmio::LOCAL_BASE,
  ]
  .into_iter()
  .map(|base| {
    MemoryRegion::from_size(PhysAddr::new(base as u64), memory::PAGE_SIZE as u64)
      .expect("Invalid MMIO page")
  })
}
