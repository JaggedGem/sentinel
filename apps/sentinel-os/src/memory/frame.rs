#![expect(dead_code, reason = "will be used for the PMM")]

use sentinel_layout::PAGE_SIZE;

use crate::memory::{
  address::{MemoryAddress, PhysAddr},
  region::{MemoryRegion, RangeError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
  UnalignedStartingAddress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysFrame(PhysAddr);

impl PhysFrame {
  pub fn new(addr: PhysAddr) -> Result<Self, FrameError> {
    if !addr.is_aligned(PAGE_SIZE) {
      return Err(FrameError::UnalignedStartingAddress);
    }

    Ok(Self(addr))
  }

  pub fn containing(addr: PhysAddr) -> Self {
    Self(addr.align_down(PAGE_SIZE))
  }

  pub fn start_address(self) -> PhysAddr {
    self.0
  }

  pub fn end_address(self) -> Option<PhysAddr> {
    self.0.checked_add(PAGE_SIZE as u64)
  }

  pub fn checked_add(self, count: usize) -> Option<Self> {
    let offset = count.checked_mul(PAGE_SIZE)?;
    self.0.checked_add(offset as u64).map(Self)
  }

  pub fn checked_sub(self, count: usize) -> Option<Self> {
    let offset = count.checked_mul(PAGE_SIZE)?;
    self.0.checked_sub(offset as u64).map(Self)
  }

  pub fn region(self) -> Result<MemoryRegion, RangeError> {
    MemoryRegion::from_size(self.0, PAGE_SIZE as u64)
  }
}
