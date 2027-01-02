use core::{
  alloc::Layout,
  ops::Range,
  ptr::{NonNull, with_exposed_provenance_mut},
};

use crate::memory::address::{MemoryAddress, VirtAddr};

use super::{
  HeapStats,
  free_list::{BLOCK_ALIGN, FreeList, MIN_BLOCK_SIZE},
};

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

#[repr(C)]
struct AllocationHeader {
  prefix_len: usize,
  reserved_size: usize,
}

const _: () = assert!(size_of::<AllocationHeader>().is_multiple_of(BLOCK_ALIGN));

impl AllocationHeader {
  fn before(payload: usize) -> *mut Self {
    // Use the arena's provenance even if the caller reborrowed only the payload.
    with_exposed_provenance_mut(payload - size_of::<Self>())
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

  pub(crate) fn stats(&self) -> HeapStats {
    let capacity = self.free_list.capacity();
    let free = self.free_list.stats();
    HeapStats {
      capacity,
      allocated_bytes: capacity - free.free_bytes,
      free_bytes: free.free_bytes,
      free_blocks: free.free_blocks,
      largest_free_block: free.largest_free_block,
    }
  }

  /// Reserves the first span that fits. A zero-sized layout reserves a minimum-sized block.
  pub(crate) fn allocate(&mut self, layout: Layout) -> Option<HeapAllocation> {
    self.reserve(layout, Layout::new::<()>())
  }

  /// Reserves a payload and stores its reserved extent immediately before it.
  pub(crate) fn allocate_raw(&mut self, layout: Layout) -> Option<NonNull<u8>> {
    let allocation = self.reserve(layout, Layout::new::<AllocationHeader>())?;
    let address = allocation.start.addr();
    let header = AllocationHeader {
      prefix_len: address - allocation.reserved.start,
      reserved_size: allocation.reserved.len(),
    };
    let ptr = with_exposed_provenance_mut(address);

    // SAFETY: The reserved span contains the aligned header and payload. The
    // arena has a nonzero base, so the payload pointer is non-null.
    unsafe {
      AllocationHeader::before(address).write(header);
      Some(NonNull::new_unchecked(ptr))
    }
  }

  fn reserve(&mut self, layout: Layout, header: Layout) -> Option<HeapAllocation> {
    let size = layout
      .size()
      .max(1)
      .checked_add(header.size())?
      .max(MIN_BLOCK_SIZE)
      .checked_next_multiple_of(BLOCK_ALIGN)?;
    let alignment = layout.align().max(header.align()).max(BLOCK_ALIGN);

    self.free_list.take(|block| {
      let payload_min = block.start.checked_add(header.size())?;
      let start = VirtAddr::new(payload_min).checked_align_up(alignment)?;
      let header_start = start.addr() - header.size();
      let end = header_start.checked_add(size)?;
      if end > block.end {
        return None;
      }

      let reserved_start = if header_start - block.start < MIN_BLOCK_SIZE {
        block.start
      } else {
        header_start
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

  /// # Safety
  /// The pointer must come from a live raw allocation made by this allocator
  /// with the given layout. All accesses to the allocation must have ended.
  pub(crate) unsafe fn deallocate_raw(&mut self, ptr: NonNull<u8>, _layout: Layout) {
    let address = ptr.addr().get();
    // SAFETY: The caller supplies a live raw allocation with an initialized header.
    let header = unsafe { AllocationHeader::before(address).read() };
    let start = address - header.prefix_len;
    let end = start + header.reserved_size;
    // SAFETY: The header records the exact span relinquished by the caller.
    unsafe { self.free_list.insert(start..end) };
  }
}
