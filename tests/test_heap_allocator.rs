use core::{alloc::Layout, ptr::with_exposed_provenance_mut};

use pretty_assertions::assert_eq;

use crate::memory::{
  address::{MemoryAddress, VirtAddr},
  heap::{
    HeapAllocation,
    allocator::HeapAllocator,
    free_list::{BLOCK_ALIGN, MIN_BLOCK_SIZE},
  },
};

#[repr(align(256))]
struct Storage([u8; 512]);

fn with_allocator(offset: usize, capacity: usize, test: impl FnOnce(&mut HeapAllocator, VirtAddr)) {
  let mut storage = Storage([0; 512]);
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
  let whole = allocate(allocator, capacity, 1);
  assert_eq!(whole.start(), base);
  assert!(allocator.allocate(Layout::new::<u8>()).is_none());
  // SAFETY: Nothing accessed the allocation.
  unsafe { allocator.deallocate(whole) };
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
    assert!(
      allocator
        .allocate(Layout::from_size_align(65, 1).unwrap())
        .is_none()
    );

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
