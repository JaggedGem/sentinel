//! A nonempty physical byte range includes its start and excludes its end. Adjacent ranges
//! share a boundary without overlapping.
//!
//! References
//! - [Reservation traversal](map.rs#L131)

use crate::memory::address::{MemoryAddress, PhysAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
  InvalidBounds,
  ZeroSize,
  AddressOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtractResult {
  Empty,
  Left(MemoryRegion),
  Right(MemoryRegion),
  Split {
    left: MemoryRegion,
    right: MemoryRegion,
  },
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

  #[expect(dead_code, reason = "Checks region bounds during address mapping")]
  pub fn contains(self, addr: PhysAddr) -> bool {
    addr >= self.start && addr < self.end
  }

  #[expect(dead_code, reason = "Detects overlapping ranges before mapping")]
  pub fn overlaps(self, other: Self) -> bool {
    self.start < other.end && other.start < self.end
  }

  // returns the overlapping region or None if there is no overlap
  pub fn intersection(self, other: Self) -> Option<Self> {
    Self::new(self.start.max(other.start), self.end.min(other.end)).ok()
  }

  pub fn start(self) -> PhysAddr {
    self.start
  }
  pub fn end(self) -> PhysAddr {
    self.end
  }

  /// Return the parts of this region below and above the removed range.
  /// For disjoint ranges, the side indicates where the entire region lies.
  pub fn subtract(self, other: Self) -> SubtractResult {
    let Some(intersection) = self.intersection(other) else {
      return if self.end <= other.start {
        SubtractResult::Left(self)
      } else {
        SubtractResult::Right(self)
      };
    };

    let left = (self.start < intersection.start).then_some(Self {
      start: self.start,
      end: intersection.start,
    });

    let right = (intersection.end < self.end).then_some(Self {
      start: intersection.end,
      end: self.end,
    });

    match (left, right) {
      (Some(left), Some(right)) => SubtractResult::Split { left, right },
      (Some(left), None) => SubtractResult::Left(left),
      (None, Some(right)) => SubtractResult::Right(right),
      (None, None) => SubtractResult::Empty,
    }
  }

  pub fn align_inward(self, alignment: usize) -> Result<Self, RangeError> {
    let start = self
      .start
      .checked_align_up(alignment)
      .ok_or(RangeError::AddressOverflow)?;
    let end = self.end.align_down(alignment);

    if start >= end {
      return Err(RangeError::ZeroSize);
    }

    Self::new(start, end)
  }

  #[expect(dead_code, reason = "Includes partially covered pages in mappings")]
  pub fn align_outward(self, alignment: usize) -> Result<Self, RangeError> {
    Self::new(
      self.start.align_down(alignment),
      self
        .end
        .checked_align_up(alignment)
        .ok_or(RangeError::AddressOverflow)?,
    )
  }
}

impl core::fmt::Display for MemoryRegion {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(f, "[{}; {})", self.start, self.end)
  }
}
