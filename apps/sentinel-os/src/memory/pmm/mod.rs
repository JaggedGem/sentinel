mod allocator;
mod bitmap;
mod layout;

use crate::memory::{
  map::MemoryMap,
  pmm::{allocator::FrameAllocator, layout::PmmLayout},
};

pub fn prepare(memory_map: MemoryMap) -> (MemoryMap, PmmLayout) {
  layout::prepare(memory_map)
    .expect("PMM initialization requires a valid reserved region of memory")
}

/// # Safety
///
/// The caller must guarantee that:
/// - The metadata region is identity-mapped and writable.
/// - The metadata region is exclusively owned by this allocator.
/// - The memory map corresponds to the supplied layout.
/// - Initialization occurs only once for this managed region.
pub unsafe fn init(memory_map: &MemoryMap, layout: PmmLayout) -> FrameAllocator<'static> {
  unsafe {
    allocator::init(memory_map, layout).expect("Frame allocator initialization must be successful")
  }
}
