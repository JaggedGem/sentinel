#![expect(dead_code, reason = "will be used when necessary")]

mod allocator;
mod bitmap;
mod layout;

pub use allocator::{AllocatedFrame, AllocatedFrameRun, FrameAllocatorError, PmmStats};

use core::num::NonZeroUsize;

use crate::{
  memory::{
    address::PhysAddr,
    map::MemoryMap,
    pmm::{allocator::FrameAllocator, layout::PmmLayout},
  },
  sync::critical_section::IrqMutex,
};

static PMM: IrqMutex<Option<FrameAllocator<'static>>> = IrqMutex::new(None);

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
pub unsafe fn init(memory_map: &MemoryMap, layout: PmmLayout) {
  PMM.with(|var| {
    if var.is_some() {
      panic!("The PMM must be initialized only once");
    }

    let allocator = unsafe {
      allocator::init(memory_map, layout)
        .expect("Frame allocator initialization must be successful")
    };
    *var = Some(allocator);
  })
}

fn with_allocator<R>(operation: impl FnOnce(&mut FrameAllocator<'static>) -> R) -> R {
  PMM.with(|var| {
    let alloc = var
      .as_mut()
      .expect("The PMM must be initialized before interactions with it");
    operation(alloc)
  })
}

// single frame operations
pub fn allocate_frame() -> Result<AllocatedFrame, FrameAllocatorError> {
  with_allocator(|alloc| alloc.allocate_frame())
}

pub fn free_frame(frame: AllocatedFrame) -> Result<(), FrameAllocatorError> {
  with_allocator(|alloc| alloc.free_frame(frame))
}

// contiguous frame operations
pub fn allocate_frames(
  count: NonZeroUsize,
  alignment_frames: NonZeroUsize,
  max_address: Option<PhysAddr>,
) -> Result<AllocatedFrameRun, FrameAllocatorError> {
  with_allocator(|alloc| alloc.allocate_frames(count, alignment_frames, max_address))
}

pub fn free_frames(frames: AllocatedFrameRun) -> Result<(), FrameAllocatorError> {
  with_allocator(|alloc| alloc.free_frames(frames))
}

pub fn stats() -> PmmStats {
  with_allocator(|alloc| alloc.stats())
}
