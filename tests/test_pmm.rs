use crate::memory::{
  PAGE_SIZE,
  address::{MemoryAddress, PhysAddr},
  map::{MemoryMapBuilder, ReservationKind},
  pmm,
  region::MemoryRegion,
};
use core::num::NonZeroUsize;
use pretty_assertions::assert_eq;

fn nz(value: usize) -> NonZeroUsize {
  NonZeroUsize::new(value).unwrap()
}

// Start RAM one page past a four-page boundary. Only the metadata page
// needs host backing because the allocator never dereferences data frames.
#[repr(align(16384))]
struct Metadata([u8; 2 * PAGE_SIZE]);

fn ram() -> (MemoryMapBuilder, impl Fn(usize) -> PhysAddr) {
  let storage = Box::leak(Box::new(Metadata([0; 2 * PAGE_SIZE])));
  let base = storage.0.as_mut_ptr() as u64 + PAGE_SIZE as u64;
  let page = move |index: usize| PhysAddr::new(base + (index * PAGE_SIZE) as u64);
  let region = MemoryRegion::new(page(0), page(135)).unwrap();
  (MemoryMapBuilder::new(region), page)
}

#[test]
fn pmm_allocates_and_reclaims_frames() {
  let (mut builder, page) = ram();
  builder
    .reserve(
      MemoryRegion::new(page(4), page(5)).unwrap(),
      ReservationKind::Boot,
    )
    .unwrap();
  let (map, layout) = pmm::prepare(builder.finalize());
  // SAFETY: Each fixture owns a fresh, permanently backed metadata page at index zero.
  unsafe { pmm::init(&map, layout) };

  // The global PMM can only be initialized once per process.
  aligns_physical_frames_before_and_after_a_reservation(&page);
  address_limit_includes_the_last_byte(&page);
  freeing_across_bitmap_words_preserves_neighbors(&page);
  assert_eq!(pmm::stats().unallocated_frames, 133);
}

fn aligns_physical_frames_before_and_after_a_reservation(page: &impl Fn(usize) -> PhysAddr) {
  let run = pmm::allocate_frames(nz(2), nz(4), None).unwrap();
  assert_eq!(run.region().start(), page(7));
  pmm::free_frames(run).unwrap();
  let single = pmm::allocate_frames(nz(1), nz(4), None).unwrap();
  assert_eq!(single.region().start(), page(3));
  assert_eq!(pmm::stats().reserved_frames, 2);
  pmm::free_frames(single).unwrap();
}

fn address_limit_includes_the_last_byte(page: &impl Fn(usize) -> PhysAddr) {
  for limit in [
    page(0).checked_sub(1).unwrap(),
    page(3).checked_sub(2).unwrap(),
  ] {
    assert!(pmm::allocate_frames(nz(2), nz(1), Some(limit)).is_err());
  }
  assert_eq!(pmm::stats().unallocated_frames, 133);
  let run = pmm::allocate_frames(nz(2), nz(1), page(3).checked_sub(1)).unwrap();
  assert_eq!(run.region().end(), page(3));
  pmm::free_frames(run).unwrap();
}

fn freeing_across_bitmap_words_preserves_neighbors(page: &impl Fn(usize) -> PhysAddr) {
  // Fill pages 1–3 before the reservation so pages 5 and 134 flank the run.
  let prefix = pmm::allocate_frames(nz(3), nz(1), None).unwrap();
  let first = pmm::allocate_frame().unwrap();
  let run = pmm::allocate_frames(nz(128), nz(1), Some(PhysAddr::new(u64::MAX))).unwrap();
  let last = pmm::allocate_frame().unwrap();
  assert_eq!(pmm::stats().unallocated_frames, 0);
  pmm::free_frames(run).unwrap();
  assert_eq!(pmm::stats().allocated_frames, 5);
  let again = pmm::allocate_frames(nz(128), nz(1), None).unwrap();
  assert_eq!(
    again.region(),
    MemoryRegion::new(page(6), page(134)).unwrap()
  );
  pmm::free_frames(again).unwrap();
  pmm::free_frame(first).unwrap();
  pmm::free_frame(last).unwrap();
  pmm::free_frames(prefix).unwrap();
}
