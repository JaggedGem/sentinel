//! Keep physical and virtual addresses distinct. Alignment arguments are powers of two in
//! bytes. Checked operations report overflow with None.
//!
//! References
//! - [Physical range arithmetic](region.rs#L46)
//! - [Virtual address limits](../arch/aarch64/mmu/mod.rs#L11)

use sentinel_bitops::BitOps;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysAddr(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[expect(
  dead_code,
  reason = "Represents virtual addresses for future MMU mappings"
)]
pub struct VirtAddr(usize);

pub trait MemoryAddress<T>: Copy {
  fn new(addr: T) -> Self;
  fn addr(self) -> T;
  #[expect(
    dead_code,
    reason = "Validates page alignment when setting up MMU mappings"
  )]
  fn is_aligned(self, alignment: usize) -> bool;
  fn align_down(self, alignment: usize) -> Self;
  #[expect(
    dead_code,
    reason = "Rounds addresses up when computing page boundaries"
  )]
  fn align_up(self, alignment: usize) -> Self;
  fn checked_align_up(self, alignment: usize) -> Option<Self>;
  fn checked_add(self, offset: T) -> Option<Self>;
  #[expect(
    dead_code,
    reason = "Supports subtracting mapping offsets with underflow checks"
  )]
  fn checked_sub(self, offset: T) -> Option<Self>;
}

const fn assert_power_of_2(alignment: usize) {
  assert!(
    alignment.is_power_of_two(),
    "Alignment must be a non-zero power of two"
  );
}

impl MemoryAddress<u64> for PhysAddr {
  fn new(addr: u64) -> Self {
    Self(addr)
  }

  fn addr(self) -> u64 {
    self.0
  }

  fn is_aligned(self, alignment: usize) -> bool {
    assert_power_of_2(alignment);

    !self.0.has_any(alignment as u64 - 1)
  }

  fn align_down(self, alignment: usize) -> Self {
    assert_power_of_2(alignment);
    let aligned = self.0.get_mask(!(alignment as u64 - 1));
    Self(aligned)
  }

  fn align_up(self, alignment: usize) -> Self {
    self.checked_align_up(alignment).expect("align_up overflow")
  }

  fn checked_align_up(self, alignment: usize) -> Option<Self> {
    assert_power_of_2(alignment);
    let mask = (alignment as u64) - 1;
    let aligned = self.0.checked_add(mask).map(|val| val.get_mask(!mask));
    aligned.map(Self)
  }

  fn checked_add(self, offset: u64) -> Option<Self> {
    self.0.checked_add(offset).map(Self)
  }

  fn checked_sub(self, offset: u64) -> Option<Self> {
    self.0.checked_sub(offset).map(Self)
  }
}

impl MemoryAddress<usize> for VirtAddr {
  fn new(addr: usize) -> Self {
    Self(addr)
  }

  fn addr(self) -> usize {
    self.0
  }

  fn is_aligned(self, alignment: usize) -> bool {
    assert_power_of_2(alignment);

    !self.0.has_any(alignment - 1)
  }

  fn align_down(self, alignment: usize) -> Self {
    assert_power_of_2(alignment);
    let aligned = self.0.get_mask(!(alignment - 1));
    Self(aligned)
  }

  fn align_up(self, alignment: usize) -> Self {
    self.checked_align_up(alignment).expect("align_up overflow")
  }

  fn checked_align_up(self, alignment: usize) -> Option<Self> {
    assert_power_of_2(alignment);
    let mask = alignment - 1;
    let aligned = self.0.checked_add(mask).map(|val| val.get_mask(!mask));
    aligned.map(Self)
  }

  fn checked_add(self, offset: usize) -> Option<Self> {
    self.0.checked_add(offset).map(Self)
  }

  fn checked_sub(self, offset: usize) -> Option<Self> {
    self.0.checked_sub(offset).map(Self)
  }
}

impl core::fmt::Display for PhysAddr {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(f, "{:#010x}", self.0)
  }
}

impl core::fmt::Display for VirtAddr {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(f, "{:#010x}", self.0)
  }
}
