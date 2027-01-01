use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::mmu::descriptor::Descriptor,
  memory::address::{MemoryAddress, VirtAddr},
};

const TABLE_ENTRY_COUNT: usize = PAGE_SIZE / core::mem::size_of::<Descriptor>();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationTableError {
  EntryAlreadyValid,
}

const _: () = {
  assert!(core::mem::size_of::<Descriptor>() == 8);
  assert!(TABLE_ENTRY_COUNT == 512);
  assert!(core::mem::align_of::<TranslationTable>() == PAGE_SIZE);
  assert!(core::mem::size_of::<TranslationTable>() == PAGE_SIZE);
};

/// A full AArch64 translation table for the 4 KiB
/// translation granule.
///
/// The table occupies exactly one page and is aligned
/// to a page boundary.
///
/// Descriptor modification methods do not perform TLB
/// invalidation or synchronization required when
/// modifying active translation tables.
#[repr(C, align(4096))]
pub struct TranslationTable {
  entries: [Descriptor; TABLE_ENTRY_COUNT],
}

impl TranslationTable {
  pub const fn empty() -> Self {
    Self {
      entries: [Descriptor::invalid(); _],
    }
  }

  // returns the stored descriptor at the provided index
  // will panic on invalid index
  pub const fn get(&self, index: usize) -> Descriptor {
    self.entries[index]
  }

  pub fn set(&mut self, index: usize, entry: Descriptor) -> Result<(), TranslationTableError> {
    if self.entries[index].is_valid() {
      return Err(TranslationTableError::EntryAlreadyValid);
    }

    self.entries[index] = entry;

    Ok(())
  }

  #[expect(dead_code, reason = "Overwrites an existing descriptor in MMU tests")]
  pub const fn replace(&mut self, index: usize, entry: Descriptor) {
    self.entries[index] = entry;
  }

  #[expect(dead_code, reason = "Invalidates a single descriptor in MMU tests")]
  pub const fn clear(&mut self, index: usize) {
    self.replace(index, Descriptor::invalid());
  }

  #[expect(dead_code, reason = "Restores an empty translation table in MMU tests")]
  pub const fn reset(&mut self) {
    self.entries = [Descriptor::invalid(); _];
  }

  pub fn virt_addr(&self) -> VirtAddr {
    VirtAddr::new(self.entries.as_ptr().addr())
  }
}
