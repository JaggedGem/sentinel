#![expect(dead_code, reason = "will be used by the pmm")]

use sentinel_layout::PAGE_SIZE;

use crate::memory::{
  map::{MemoryMap, MemoryMapError, ReservationKind},
  pmm::bitmap::Bitmap,
  region::{MemoryRegion, RangeError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmmLayoutError {
  NoManagedFrames,
  MetadataSizeOverflow,
  InsufficientContiguousMemory { required_bytes: usize },
  ReservationFailed(MemoryMapError),
  AlignmentFailed(RangeError),
}

impl From<MemoryMapError> for PmmLayoutError {
  fn from(err: MemoryMapError) -> Self {
    Self::ReservationFailed(err)
  }
}

impl From<RangeError> for PmmLayoutError {
  fn from(value: RangeError) -> Self {
    Self::AlignmentFailed(value)
  }
}

pub struct PmmLayout {
  managed_region: MemoryRegion,
  metadata_region: MemoryRegion,
  frame_count: usize,
}

impl PmmLayout {
  pub fn managed_region(&self) -> MemoryRegion {
    self.managed_region
  }

  pub fn metadata_region(&self) -> MemoryRegion {
    self.metadata_region
  }

  pub fn frame_count(&self) -> usize {
    self.frame_count
  }
}

pub fn prepare(memory_map: MemoryMap) -> Result<(MemoryMap, PmmLayout), PmmLayoutError> {
  let managed_region = memory_map.ram().align_inward(PAGE_SIZE)?;
  let frame_count = managed_region.size() as usize / PAGE_SIZE;
  let words_per_bitmap = Bitmap::required_words(frame_count);
  let metadata_bytes = words_per_bitmap
    .checked_mul(2 * size_of::<u64>())
    .and_then(|bytes| bytes.checked_next_multiple_of(PAGE_SIZE))
    .ok_or(PmmLayoutError::MetadataSizeOverflow)?;

  let Some(free_region) = memory_map
    .usable_regions()
    .find(|region| region.size() >= metadata_bytes as u64)
  else {
    return Err(PmmLayoutError::InsufficientContiguousMemory {
      required_bytes: metadata_bytes,
    });
  };

  let metadata_region = MemoryRegion::from_size(free_region.start(), metadata_bytes as u64)?;
  let mut builder = memory_map.into_builder();
  builder.reserve(metadata_region, ReservationKind::AllocatorMetadata)?;

  let layout = PmmLayout {
    managed_region,
    metadata_region,
    frame_count,
  };
  Ok((builder.finalize(), layout))
}
