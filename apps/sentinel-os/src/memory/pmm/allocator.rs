use core::{ptr::write_bytes, slice::from_raw_parts_mut};

use sentinel_layout::PAGE_SIZE;

use crate::memory::{
  address::MemoryAddress,
  frame::PhysFrame,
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
  OutOfMemory,
}

impl From<BitmapError> for FrameAllocatorError {
  fn from(value: BitmapError) -> Self {
    Self::Bitmap(value)
  }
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

#[must_use]
pub struct AllocatedFrame {
  frame: PhysFrame,
}

#[expect(dead_code, reason = "will be used for integration")]
impl AllocatedFrame {
  pub fn frame(&self) -> PhysFrame {
    self.frame
  }
}

#[expect(dead_code, reason = "will be used for actual implementation")]
pub struct FrameAllocator<'a> {
  managed_region: MemoryRegion,
  eligible: Bitmap<'a>,
  used: Bitmap<'a>,
}

#[expect(dead_code, reason = "will be used for integration")]
impl<'a> FrameAllocator<'a> {
  fn frame_to_index(&self, frame: PhysFrame) -> Option<usize> {
    if !self.managed_region.overlaps(frame.region().ok()?) {
      return None;
    }

    let base = self.managed_region.start();
    let frame_offset = frame.start_address().addr() - base.addr();

    (frame_offset as usize).checked_div(PAGE_SIZE)
  }

  fn index_to_frame(&self, index: usize) -> Option<PhysFrame> {
    if index >= self.eligible.len() {
      return None;
    }

    let base = self.managed_region.start();
    let frame_offset = index.checked_mul(PAGE_SIZE)?;
    let start = base.checked_add(frame_offset as u64)?;

    PhysFrame::new(start).ok()
  }

  pub fn allocate_frame(&mut self) -> Result<AllocatedFrame, FrameAllocatorError> {
    let first_clr = self
      .used
      .find_first_clear()
      .ok_or(FrameAllocatorError::OutOfMemory)?;

    let frame = self
      .index_to_frame(first_clr)
      .expect("bitmap index must correspond to a managed physical frame");

    self.used.set(first_clr)?;

    Ok(AllocatedFrame { frame })
  }

  pub fn free_frame(&mut self, frame: AllocatedFrame) -> Result<(), FrameAllocatorError> {
    let index = self
      .frame_to_index(frame.frame)
      .expect("allocated frame must belong to the managed region");

    debug_assert!(self.eligible.get(index)?);
    debug_assert!(self.used.get(index)?);

    self.used.clear(index)?;

    Ok(())
  }

  pub fn total_frames(&self) -> usize {
    self.used.len()
  }

  pub fn reserved_frames(&self) -> usize {
    self.eligible.count_clear()
  }

  pub fn allocated_frames(&self) -> usize {
    self.used.count_set() - self.reserved_frames()
  }

  pub fn free_frames(&self) -> usize {
    self.used.count_clear()
  }
}
