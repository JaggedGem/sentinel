use core::{ptr::write_bytes, slice::from_raw_parts_mut};

use sentinel_layout::PAGE_SIZE;

use crate::memory::{
  address::MemoryAddress,
  map::MemoryMap,
  pmm::{
    bitmap::{Bitmap, BitmapError},
    layout::PmmLayout,
  },
  region::MemoryRegion,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAllocatorError {
  Bitmap(BitmapError),
}

impl From<BitmapError> for FrameAllocatorError {
  fn from(value: BitmapError) -> Self {
    Self::Bitmap(value)
  }
}

#[expect(dead_code, reason = "will be used for actual implementation")]
pub struct FrameAllocator<'a> {
  managed_region: MemoryRegion,
  eligible: Bitmap<'a>,
  used: Bitmap<'a>,
}

pub unsafe fn init(
  memory_map: &MemoryMap,
  layout: PmmLayout,
) -> Result<FrameAllocator<'static>, FrameAllocatorError> {
  // pointer is already 4 KiB aligned and by extension 8 byte aligned
  let ptr = layout.metadata_region().start().addr() as *mut u64;
  let words_per_bitmap = Bitmap::required_words(layout.frame_count());
  // overflow is not possible here because PmmLayout guarantees this invariant
  let slice_words = words_per_bitmap * 2;

  // Initialize the memory that will be used for the bitmap allocations
  unsafe {
    write_bytes(ptr, 0, slice_words);
  }

  let slice = unsafe { from_raw_parts_mut(ptr, slice_words) };
  let (eligible, used) = slice.split_at_mut(words_per_bitmap);

  let mut eligible = Bitmap::new(eligible, layout.frame_count())?;
  let mut used = Bitmap::new(used, layout.frame_count())?;

  used.fill(true);

  let base = layout.managed_region().start().addr();

  for region in memory_map.usable_regions() {
    let start = (region.start().addr() - base) as usize / PAGE_SIZE;
    let end = (region.end().addr() - base) as usize / PAGE_SIZE;

    eligible.fill_range(start..end, true)?;
    used.fill_range(start..end, false)?;
  }

  let allocator = FrameAllocator {
    managed_region: layout.managed_region(),
    eligible,
    used,
  };

  Ok(allocator)
}
