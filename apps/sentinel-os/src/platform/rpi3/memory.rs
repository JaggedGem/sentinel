use core::fmt;

use crate::{
  firmware,
  memory::{
    self,
    address::{MemoryAddress, PhysAddr},
    region::MemoryRegion,
  },
  platform::{PERIPHERAL_BASE, hardware},
  time::Clock,
};

pub enum MemoryError {
  Firmware(firmware::rpi_property::Error),
  InvalidRegion(memory::region::RangeError),
  OutsideRamBounds,
}

impl fmt::Debug for MemoryError {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Firmware(error) => formatter.debug_tuple("Firmware").field(error).finish(),
      Self::InvalidRegion(error) => formatter.debug_tuple("InvalidRegion").field(error).finish(),
      Self::OutsideRamBounds => formatter.write_str("OutsideRamBounds"),
    }
  }
}

impl From<firmware::rpi_property::Error> for MemoryError {
  fn from(value: firmware::rpi_property::Error) -> Self {
    Self::Firmware(value)
  }
}

impl From<memory::region::RangeError> for MemoryError {
  fn from(value: memory::region::RangeError) -> Self {
    Self::InvalidRegion(value)
  }
}

pub fn ram_region(clock: &Clock) -> Result<MemoryRegion, MemoryError> {
  let ram_meta = hardware::get_arm_memory(clock)?;
  let base = PhysAddr::new(ram_meta.base as u64);

  let region = MemoryRegion::from_size(base, ram_meta.size_bytes as u64)?;
  let peripheral_base = PhysAddr::new(PERIPHERAL_BASE as u64);

  if region.end() > peripheral_base {
    return Err(MemoryError::OutsideRamBounds);
  }

  Ok(region)
}

pub fn vc_ram_region(clock: &Clock) -> Result<MemoryRegion, MemoryError> {
  let ram_meta = hardware::get_videocore_memory(clock)?;
  let base = PhysAddr::new(ram_meta.base as u64);

  Ok(MemoryRegion::from_size(base, ram_meta.size_bytes as u64)?)
}
