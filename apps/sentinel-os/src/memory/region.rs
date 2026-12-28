use crate::memory::address::{MemoryAddress, PhysAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
  InvalidBounds,
  ZeroSize,
  AddressOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemoryRegion {
  start: PhysAddr,
  end: PhysAddr,
}

impl MemoryRegion {
  pub fn new(start: PhysAddr, end: PhysAddr) -> Result<Self, RangeError> {
    if start > end {
      return Err(RangeError::InvalidBounds);
    }

    if start == end {
      return Err(RangeError::ZeroSize);
    }

    Ok(Self { start, end })
  }

  pub fn from_size(start: PhysAddr, size: u64) -> Result<Self, RangeError> {
    match start.checked_add(size) {
      Some(val) => Self::new(start, val),
      None => Err(RangeError::AddressOverflow),
    }
  }

  pub fn size(self) -> u64 {
    self.end.addr() - self.start.addr()
  }

  pub fn contains(self, addr: PhysAddr) -> bool {
    addr >= self.start && addr < self.end
  }

  pub fn overlaps(self, other: Self) -> bool {
    self.start < other.end && other.start < self.end
  }

  pub fn intersection(self, other: Self) -> Option<Self> {
    Self::new(self.start.max(other.start), self.end.min(other.end)).ok()
  }

  pub fn start(self) -> PhysAddr {
    self.start
  }
  pub fn end(self) -> PhysAddr {
    self.end
  }
}
