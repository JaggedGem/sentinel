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
