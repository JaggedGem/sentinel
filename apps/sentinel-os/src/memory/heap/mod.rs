#![expect(dead_code, reason = "will be used for the heap allocator")]

#[cfg(not(test))]
mod allocator;
#[cfg(test)]
pub(crate) mod allocator;
mod arena;
#[cfg(not(test))]
mod free_list;
#[cfg(test)]
pub(crate) mod free_list;
#[cfg(not(test))]
mod global;

use core::{alloc::Layout, num::NonZeroUsize, ptr::NonNull};

use sentinel_layout::PAGE_SIZE;

use crate::{
  memory::{address::VirtAddr, heap::arena::HeapArena, region::MemoryRegion},
  sync::critical_section::IrqMutex,
};

pub use allocator::HeapAllocation;
use allocator::HeapAllocator;

struct Heap {
  arena: HeapArena,
  allocator: HeapAllocator,
}

static HEAP: IrqMutex<Option<Heap>> = IrqMutex::new(None);

// 1 MiB in bytes
const HEAP_ARENA_SIZE: usize = 1024 * 1024;
const HEAP_ARENA_FRAME_COUNT: NonZeroUsize = {
  assert!(
    HEAP_ARENA_SIZE.is_multiple_of(PAGE_SIZE),
    "Heap arena size must be a multiple of the page size"
  );
  NonZeroUsize::new(HEAP_ARENA_SIZE / PAGE_SIZE).expect("Heap arena must span at least one frame")
};

/// Reserves the heap arena and initializes its allocator.
///
/// # Safety
/// Usable RAM managed by the initialized PMM must be identity-mapped as
/// writable memory for the lifetime of the heap.
pub unsafe fn init() {
  HEAP.with(|entry| {
    if entry.is_some() {
      panic!("The heap arena must be initialized only once");
    }

    let arena = HeapArena::reserve(HEAP_ARENA_FRAME_COUNT)
      .expect("Heap arena initialization must be successful");
    // SAFETY: The caller guarantees the mapping and the PMM reserved these
    // frames exclusively for the kernel heap.
    let allocator = unsafe { HeapAllocator::initialize(arena.start(), arena.size()) };
    *entry = Some(Heap { arena, allocator });
  })
}

fn with_heap<R>(operation: impl FnOnce(&mut Heap) -> R) -> R {
  HEAP.with(|entry| {
    let heap = entry
      .as_mut()
      .expect("The heap must be initialized before use");
    operation(heap)
  })
}

pub fn is_initialized() -> bool {
  HEAP.with(|entry| entry.is_some())
}

/// Allocates a region that satisfies `layout`. Returns `None` if no free block fits.
/// A zero-sized layout reserves a minimum-sized block.
pub fn allocate(layout: Layout) -> Option<HeapAllocation> {
  with_heap(|heap| heap.allocator.allocate(layout))
}

/// Returns an allocation to the kernel heap.
///
/// # Safety
/// The caller must have ended all access to the allocation before freeing it.
pub unsafe fn deallocate(allocation: HeapAllocation) {
  with_heap(|heap| {
    // SAFETY: The caller relinquishes access and the heap lock serializes updates.
    unsafe { heap.allocator.deallocate(allocation) };
  });
}

fn allocate_raw(layout: Layout) -> Option<NonNull<u8>> {
  with_heap(|heap| heap.allocator.allocate_raw(layout))
}

/// # Safety
/// The pointer must be a live raw allocation from this heap with the given
/// layout, and the caller must have ended all accesses to it.
unsafe fn deallocate_raw(ptr: NonNull<u8>, layout: Layout) {
  with_heap(|heap| {
    // SAFETY: The caller relinquishes the raw allocation while the heap is locked.
    unsafe { heap.allocator.deallocate_raw(ptr, layout) };
  });
}

#[derive(Debug, Clone, Copy)]
pub struct HeapInfo {
  pub base: VirtAddr,
  pub capacity: usize,
  pub backing: MemoryRegion,
}

pub fn info() -> HeapInfo {
  with_heap(|heap| HeapInfo {
    base: heap.arena.start(),
    capacity: heap.arena.size(),
    backing: heap.arena.physical_region(),
  })
}

/// The current usage of the heap arena, in bytes unless otherwise noted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapStats {
  pub capacity: usize,
  /// Reserved spans include payloads, allocation headers, padding and absorbed fragments.
  pub allocated_bytes: usize,
  pub free_bytes: usize,
  /// Number of free-list nodes.
  pub free_blocks: usize,
  pub largest_free_block: usize,
}

/// Takes a snapshot by walking the free list while holding the heap lock.
pub fn stats() -> HeapStats {
  with_heap(|heap| heap.allocator.stats())
}
