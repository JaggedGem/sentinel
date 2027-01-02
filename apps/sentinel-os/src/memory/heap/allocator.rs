use core::{alloc::Layout, ops::Range};

use crate::memory::address::{MemoryAddress, VirtAddr};

use super::free_list::{BLOCK_ALIGN, FreeList, MIN_BLOCK_SIZE};

/// An allocation in the kernel heap. The reserved extent includes any padding
/// that is too small to hold a free block header.
#[must_use]
pub struct HeapAllocation {
  start: VirtAddr,
  reserved: Range<usize>,
}

impl HeapAllocation {
  pub fn start(&self) -> VirtAddr {
    self.start
  }
}

pub(crate) struct HeapAllocator {
  free_list: FreeList,
}

impl HeapAllocator {
  /// # Safety
  /// The region must remain mapped as writable memory and reserved for this allocator.
  pub(crate) unsafe fn initialize(base: VirtAddr, capacity: usize) -> Self {
    // SAFETY: The caller supplies the allocator's exclusively owned region.
    let free_list = unsafe { FreeList::initialize(base, capacity) };
    Self { free_list }
  }

  /// Reserves the first span that fits. A zero-sized layout reserves a minimum-sized block.
  pub(crate) fn allocate(&mut self, layout: Layout) -> Option<HeapAllocation> {
    let size = layout
      .size()
      .max(MIN_BLOCK_SIZE)
      .checked_next_multiple_of(BLOCK_ALIGN)?;
    let alignment = layout.align().max(BLOCK_ALIGN);

    self.free_list.take(|block| {
      let start = VirtAddr::new(block.start).checked_align_up(alignment)?;
      let end = start.addr().checked_add(size)?;
      if end > block.end {
        return None;
      }

      let reserved_start = if start.addr() - block.start < MIN_BLOCK_SIZE {
        block.start
      } else {
        start.addr()
      };
      let reserved_end = if block.end - end < MIN_BLOCK_SIZE {
        block.end
      } else {
        end
      };
      let reserved = reserved_start..reserved_end;

      Some((reserved.clone(), HeapAllocation { start, reserved }))
    })
  }

  /// # Safety
  /// The caller must end all access to the allocation before freeing it.
  pub(crate) unsafe fn deallocate(&mut self, allocation: HeapAllocation) {
    // SAFETY: The caller relinquishes the span when returning the allocation.
    unsafe { self.free_list.insert(allocation.reserved) };
  }
}
