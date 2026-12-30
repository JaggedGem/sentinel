//! Split a virtual address for a 4 KiB translation granule. A table holds 512 eight-byte
//! entries, so each full level consumes nine bits. Only two bits remain for level 1 with a
//! 32-bit address.
//!
//! References
//! - [Arm Memory management §7.1, 4 KiB table indices and starting level](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=19)
//! - [Kernel address widths](mod.rs#L11)

use sentinel_bitops::BitOps;

use crate::{
  arch::aarch64::mmu::{VA_BITS, VA_MAX},
  memory::address::{MemoryAddress, VirtAddr},
};

const PAGE_OFFSET_WIDTH: u32 = 12;
const TABLE_INDEX_WIDTH: u32 = 9;

const L1_SHIFT: u32 = L2_SHIFT + TABLE_INDEX_WIDTH;
const L2_SHIFT: u32 = L3_SHIFT + TABLE_INDEX_WIDTH;
const L3_SHIFT: u32 = PAGE_OFFSET_WIDTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationAddress(VirtAddr);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationAddressError {
  OutsideAddressSpace,
}

impl TranslationAddress {
  pub fn new(addr: VirtAddr) -> Result<Self, TranslationAddressError> {
    if addr.addr() > VA_MAX as usize {
      return Err(TranslationAddressError::OutsideAddressSpace);
    }

    Ok(Self(addr))
  }

  pub fn addr(self) -> VirtAddr {
    self.0
  }

  pub fn l1_index(self) -> usize {
    self
      .0
      .addr()
      .get_field::<L1_SHIFT, { VA_BITS - L1_SHIFT }>()
  }

  pub fn l2_index(self) -> usize {
    self.0.addr().get_field::<L2_SHIFT, TABLE_INDEX_WIDTH>()
  }

  pub fn l3_index(self) -> usize {
    self.0.addr().get_field::<L3_SHIFT, TABLE_INDEX_WIDTH>()
  }

  pub fn page_offset(self) -> usize {
    self.0.addr().get_field::<0, PAGE_OFFSET_WIDTH>()
  }

  pub fn l2_block_offset(self) -> usize {
    self.0.addr().get_field::<0, L2_SHIFT>()
  }
}
