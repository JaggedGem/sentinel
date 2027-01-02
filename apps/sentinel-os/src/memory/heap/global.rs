//! Rust's global allocator for the boot core. Initialize the heap before use.
//! Heap operations and their panic path must stay allocation-free.

use core::{
  alloc::{GlobalAlloc, Layout},
  ptr::{self, NonNull},
};

struct KernelGlobalAllocator;

#[global_allocator]
static GLOBAL_ALLOCATOR: KernelGlobalAllocator = KernelGlobalAllocator;

// SAFETY: The heap serializes access on the boot core and handles allocation
// metadata and alignment. The kernel panic handler halts on invariant failures.
unsafe impl GlobalAlloc for KernelGlobalAllocator {
  unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    super::allocate_raw(layout).map_or(ptr::null_mut(), NonNull::as_ptr)
  }

  unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
    // SAFETY: GlobalAlloc requires a live allocation from this allocator and
    // the same layout used to allocate it.
    unsafe { super::deallocate_raw(NonNull::new_unchecked(ptr), layout) };
  }
}
