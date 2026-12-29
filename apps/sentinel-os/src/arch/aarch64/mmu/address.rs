use crate::{
  arch::aarch64::mmu::{VA_BITS, VA_MAX},
  memory::address::{MemoryAddress, VirtAddr},
};

const PAGE_OFFSET_WIDTH: usize = 12;
const TABLE_INDEX_WIDTH: usize = 9;

const L1_SHIFT: usize = L2_SHIFT + TABLE_INDEX_WIDTH;
const L2_SHIFT: usize = L3_SHIFT + TABLE_INDEX_WIDTH;
const L3_SHIFT: usize = PAGE_OFFSET_WIDTH;

const INDEX_MASK: usize = (1 << TABLE_INDEX_WIDTH) - 1;
const L1_INDEX_MASK: usize = (1 << (VA_BITS as usize - L1_SHIFT)) - 1;
const PAGE_OFFSET_MASK: usize = (1 << PAGE_OFFSET_WIDTH) - 1;
const L2_BLOCK_OFFSET_MASK: usize = (1 << L2_SHIFT) - 1;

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
    (self.0.addr() >> L1_SHIFT) & L1_INDEX_MASK
  }

  pub fn l2_index(self) -> usize {
    (self.0.addr() >> L2_SHIFT) & INDEX_MASK
  }

  pub fn l3_index(self) -> usize {
    (self.0.addr() >> L3_SHIFT) & INDEX_MASK
  }

  pub fn page_offset(self) -> usize {
    self.0.addr() & PAGE_OFFSET_MASK
  }

  pub fn l2_block_offset(self) -> usize {
    self.0.addr() & L2_BLOCK_OFFSET_MASK
  }
}
