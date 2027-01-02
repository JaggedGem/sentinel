use core::{
  alloc::Layout,
  ptr::{NonNull, with_exposed_provenance_mut},
};

use pretty_assertions::assert_eq;

use crate::memory::{
  address::{MemoryAddress, VirtAddr},
  heap::{
    HeapAllocation, HeapStats,
    allocator::HeapAllocator,
    free_list::{BLOCK_ALIGN, MIN_BLOCK_SIZE},
  },
};

const STORAGE_SIZE: usize = 16 * 1024;

#[repr(align(4096))]
struct Storage([u8; STORAGE_SIZE]);

const RAW_HEADER_SIZE: usize = 2 * size_of::<usize>();

fn with_allocator(offset: usize, capacity: usize, test: impl FnOnce(&mut HeapAllocator, VirtAddr)) {
  let mut storage = Storage([0; STORAGE_SIZE]);
  let address = storage.0[offset..offset + capacity]
    .as_mut_ptr()
    .expose_provenance();
  let base = VirtAddr::new(address);
  // SAFETY: The test owns the aligned span until the allocator is discarded.
  let mut allocator = unsafe { HeapAllocator::initialize(base, capacity) };
  test(&mut allocator, base);
}

fn allocate(allocator: &mut HeapAllocator, size: usize, alignment: usize) -> HeapAllocation {
  allocator
    .allocate(Layout::from_size_align(size, alignment).unwrap())
    .unwrap()
}

fn assert_full_arena_available(allocator: &mut HeapAllocator, base: VirtAddr, capacity: usize) {
  let fully_free = HeapStats {
    capacity,
    allocated_bytes: 0,
    free_bytes: capacity,
    free_blocks: 1,
    largest_free_block: capacity,
  };
  assert_eq!(allocator.stats(), fully_free);
  let whole = allocate(allocator, capacity, 1);
  assert_eq!(whole.start(), base);
  let exhausted = HeapStats {
    capacity,
    allocated_bytes: capacity,
    free_bytes: 0,
    free_blocks: 0,
    largest_free_block: 0,
  };
  assert!(allocator.allocate(Layout::new::<u8>()).is_none());
  assert_eq!(allocator.stats(), exhausted);
  // SAFETY: Nothing accessed the allocation.
  unsafe { allocator.deallocate(whole) };
  assert_eq!(allocator.stats(), fully_free);
}

#[test]
fn initial_statistics_cover_the_entire_arena() {
  let capacity = 256;
  with_allocator(0, capacity, |allocator, base| {
    assert_full_arena_available(allocator, base, capacity);
  });
}

#[test]
fn first_fit_splits_and_reuses_aligned_fragments() {
  let capacity = 256;
  with_allocator(0, capacity, |allocator, base| {
    let first = allocate(allocator, 48, 1);
    let aligned = allocate(allocator, 17, 128);
    assert_eq!(aligned.start(), base.checked_add(128).unwrap());
    let prefix = allocate(allocator, 80, 1);
    assert_eq!(prefix.start(), base.checked_add(48).unwrap());

    let payload = with_exposed_provenance_mut::<u8>(aligned.start().addr());
    // SAFETY: The aligned allocation owns these 17 bytes and is still live.
    unsafe { payload.write_bytes(0x5a, 17) };
    // SAFETY: Neither of these allocations is in use.
    unsafe {
      allocator.deallocate(prefix);
      allocator.deallocate(first);
    }
    // SAFETY: The aligned allocation is still live and the bytes were initialized above.
    assert_eq!(
      unsafe { core::slice::from_raw_parts(payload, 17) },
      &[0x5a; 17]
    );
    // SAFETY: All accesses to the aligned allocation have ended.
    unsafe { allocator.deallocate(aligned) };

    assert_full_arena_available(allocator, base, capacity);
  });
}

#[test]
fn undersized_fragments_are_recovered_on_free() {
  let capacity = MIN_BLOCK_SIZE + 2 * BLOCK_ALIGN;
  with_allocator(BLOCK_ALIGN, capacity, |allocator, base| {
    let allocation = allocate(allocator, 0, MIN_BLOCK_SIZE);
    assert_eq!(allocation.start(), base.checked_add(BLOCK_ALIGN).unwrap());
    assert!(allocator.allocate(Layout::new::<u8>()).is_none());
    // SAFETY: The zero-sized allocation was never accessed.
    unsafe { allocator.deallocate(allocation) };
    assert_full_arena_available(allocator, base, capacity);
  });
}

#[test]
fn fragmented_list_skips_small_blocks_and_coalesces_both_neighbors() {
  let capacity = 256;
  with_allocator(0, capacity, |allocator, base| {
    let first = allocate(allocator, 64, 1);
    let middle = allocate(allocator, 64, 1);
    let third = allocate(allocator, 64, 1);
    let last = allocate(allocator, 64, 1);
    assert!(allocator.allocate(Layout::new::<u8>()).is_none());
    // SAFETY: Neither allocation is in use.
    unsafe {
      allocator.deallocate(first);
      allocator.deallocate(last);
    }
    let fragmented = HeapStats {
      capacity,
      allocated_bytes: 128,
      free_bytes: 128,
      free_blocks: 2,
      largest_free_block: 64,
    };
    assert_eq!(allocator.stats(), fragmented);
    assert!(
      allocator
        .allocate(Layout::from_size_align(65, 1).unwrap())
        .is_none()
    );
    assert_eq!(allocator.stats(), fragmented);

    // SAFETY: The third allocation is no longer in use.
    unsafe { allocator.deallocate(third) };
    let large = allocate(allocator, 96, 1);
    assert_eq!(large.start(), base.checked_add(128).unwrap());
    // SAFETY: Neither allocation is in use. Freeing the middle joins its two neighbors.
    unsafe {
      allocator.deallocate(large);
      allocator.deallocate(middle);
    }
    assert_full_arena_available(allocator, base, capacity);
  });
}

#[test]
fn raw_allocation_preserves_its_payload_between_manual_allocations() {
  let alignment = 4096;
  let capacity = 2 * alignment;
  with_allocator(0, capacity, |allocator, base| {
    let layout = Layout::from_size_align(17, alignment).unwrap();
    let payload_extent = layout.size().next_multiple_of(BLOCK_ALIGN);
    let reserved = RAW_HEADER_SIZE + payload_extent;
    let raw = allocator.allocate_raw(layout).unwrap();
    assert_eq!(raw.addr().get(), base.addr() + alignment);
    let raw_only = HeapStats {
      capacity,
      allocated_bytes: reserved,
      free_bytes: capacity - reserved,
      free_blocks: 2,
      largest_free_block: alignment - RAW_HEADER_SIZE.min(payload_extent),
    };
    assert_eq!(allocator.stats(), raw_only);

    let prefix = allocate(allocator, alignment - RAW_HEADER_SIZE, 1);
    assert_eq!(prefix.start(), base);
    let suffix_offset = alignment + payload_extent;
    let suffix = allocate(allocator, capacity - suffix_offset, 1);
    assert_eq!(suffix.start().addr(), base.addr() + suffix_offset);
    assert_eq!(allocator.stats().allocated_bytes, capacity);

    // SAFETY: The raw allocation owns the payload and neither manual allocation is in use.
    unsafe {
      raw.as_ptr().write_bytes(0x5a, layout.size());
      allocator.deallocate(prefix);
      allocator.deallocate(suffix);
    }
    // SAFETY: The raw allocation is live and all payload bytes were initialized above.
    assert_eq!(
      unsafe { core::slice::from_raw_parts(raw.as_ptr(), layout.size()) },
      &[0x5a; 17]
    );
    assert_eq!(allocator.stats(), raw_only);
    // SAFETY: The raw allocation is live with this layout and the payload is no longer in use.
    unsafe { allocator.deallocate_raw(raw, layout) };
    assert_full_arena_available(allocator, base, capacity);
  });
}

#[test]
fn raw_deallocation_recovers_undersized_prefix_and_suffix() {
  let capacity = RAW_HEADER_SIZE + 3 * BLOCK_ALIGN;
  with_allocator(BLOCK_ALIGN, capacity, |allocator, base| {
    for size in [0, 1] {
      let layout = Layout::from_size_align(size, 4 * BLOCK_ALIGN).unwrap();
      let raw = allocator.allocate_raw(layout).unwrap();
      assert_eq!(raw.addr().get(), base.addr() + 3 * BLOCK_ALIGN);
      assert!(allocator.allocate(Layout::new::<u8>()).is_none());
      assert_eq!(
        allocator.stats(),
        HeapStats {
          capacity,
          allocated_bytes: capacity,
          free_bytes: 0,
          free_blocks: 0,
          largest_free_block: 0,
        }
      );

      // SAFETY: The raw allocation is live with this layout and was never accessed.
      unsafe { allocator.deallocate_raw(raw, layout) };
      assert_full_arena_available(allocator, base, capacity);
    }
  });
}

#[test]
fn raw_allocation_accounts_for_header_space_and_recovers_from_exhaustion() {
  let capacity = 256;
  with_allocator(0, capacity, |allocator, base| {
    let before = allocator.stats();
    for size in [capacity, isize::MAX as usize] {
      let layout = Layout::from_size_align(size, 1).unwrap();
      assert!(allocator.allocate_raw(layout).is_none());
      assert_eq!(allocator.stats(), before);
    }

    let layout = Layout::from_size_align(capacity - RAW_HEADER_SIZE, 1).unwrap();
    let raw = allocator.allocate_raw(layout).unwrap();
    assert_eq!(raw.addr().get(), base.addr() + RAW_HEADER_SIZE);
    assert!(allocator.allocate_raw(Layout::new::<u8>()).is_none());

    // SAFETY: The raw allocation is live with this layout and was never accessed.
    unsafe { allocator.deallocate_raw(raw, layout) };
    assert_full_arena_available(allocator, base, capacity);
  });
}

enum LiveAllocation {
  Manual(HeapAllocation),
  Raw(NonNull<u8>),
}

impl LiveAllocation {
  fn payload(&self) -> *mut u8 {
    match self {
      Self::Manual(allocation) => with_exposed_provenance_mut(allocation.start().addr()),
      Self::Raw(ptr) => ptr.as_ptr(),
    }
  }

  /// # Safety
  /// The allocation must belong to this allocator with the original layout,
  /// and all payload accesses must have ended.
  unsafe fn release(self, allocator: &mut HeapAllocator, layout: Layout) {
    // SAFETY: The caller relinquishes a live allocation with its original layout.
    unsafe {
      match self {
        Self::Manual(allocation) => allocator.deallocate(allocation),
        Self::Raw(ptr) => allocator.deallocate_raw(ptr, layout),
      }
    }
  }
}

#[test]
fn randomized_allocations_preserve_live_payloads_and_coalesce() {
  with_allocator(0, STORAGE_SIZE, |allocator, base| {
    let baseline = allocator.stats();
    let mut seed = 0x8b12_94c7_f0a3_d65e_u64;
    let mut next = || {
      seed ^= seed << 13;
      seed ^= seed >> 7;
      seed ^= seed << 17;
      seed as usize
    };
    let mut live: Vec<(LiveAllocation, Layout, u8)> = Vec::new();

    for step in 0..2_000 {
      let before = allocator.stats();
      if !live.is_empty() && next().is_multiple_of(4) {
        let (allocation, layout, _) = live.swap_remove(next() % live.len());
        // SAFETY: The entry came from this allocator and its payload is no longer in use.
        unsafe { allocation.release(allocator, layout) };
        assert!(allocator.stats().free_bytes >= before.free_bytes + layout.size());
      } else {
        let size = 1 + next() % 1024;
        let align = 1 << (next() % 13);
        let layout = Layout::from_size_align(size, align).unwrap();
        let allocation = if next().is_multiple_of(2) {
          allocator.allocate(layout).map(LiveAllocation::Manual)
        } else {
          allocator.allocate_raw(layout).map(LiveAllocation::Raw)
        };

        if let Some(allocation) = allocation {
          let payload = allocation.payload();
          let start = payload.addr();
          let end = start + size;
          assert_eq!(start % align, 0, "step {step}");
          assert!(start >= base.addr() && end <= base.addr() + STORAGE_SIZE);
          for (other, layout, _) in &live {
            let other_start = other.payload().addr();
            assert!(
              end <= other_start || other_start + layout.size() <= start,
              "step {step}"
            );
          }
          let pattern = next() as u8;
          // SAFETY: The allocation owns this in-bounds, non-overlapping payload.
          unsafe { payload.write_bytes(pattern, size) };
          live.push((allocation, layout, pattern));
          assert!(allocator.stats().allocated_bytes >= before.allocated_bytes + size);
        } else {
          assert_eq!(allocator.stats(), before, "step {step}");
        }
      }

      for (allocation, layout, pattern) in &live {
        // SAFETY: The payload is live and all bytes were initialized on allocation.
        let bytes = unsafe { core::slice::from_raw_parts(allocation.payload(), layout.size()) };
        assert!(bytes.iter().all(|byte| byte == pattern), "step {step}");
      }
    }

    for (allocation, layout, _) in live {
      // SAFETY: These allocations came from this allocator and all payload accesses ended.
      unsafe { allocation.release(allocator, layout) };
    }
    assert_eq!(allocator.stats(), baseline);
    assert_full_arena_available(allocator, base, STORAGE_SIZE);
  });
}
