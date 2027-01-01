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
  let region = MemoryRegion::new(page(0), page(131)).unwrap();
  (MemoryMapBuilder::new(region), page)
}

#[test]
fn aligns_physical_frames_before_and_after_a_reservation() {
  let (mut builder, page) = ram();
  builder
    .reserve(
      MemoryRegion::new(page(4), page(5)).unwrap(),
      ReservationKind::Boot,
    )
    .unwrap();
  let (map, layout) = pmm::prepare(builder.finalize());
  // SAFETY: Each fixture owns a fresh, permanently backed metadata page at index zero.
  let mut alloc = unsafe { pmm::init(&map, layout) };
  let run = alloc.allocate_frames(nz(2), nz(4), None).unwrap();
  assert_eq!(run.region().start(), page(7));
  alloc.free_frames(run).unwrap();
  let single = alloc.allocate_frames(nz(1), nz(4), None).unwrap();
  assert_eq!(single.region().start(), page(3));
  assert_eq!(alloc.reserved_frames(), 2);
}

#[test]
fn address_limit_includes_the_last_byte() {
  let (builder, page) = ram();
  let (map, layout) = pmm::prepare(builder.finalize());
  // SAFETY: The fresh metadata page is exclusively owned and permanently backed.
  let mut alloc = unsafe { pmm::init(&map, layout) };
  for limit in [
    page(0).checked_sub(1).unwrap(),
    page(3).checked_sub(2).unwrap(),
  ] {
    assert!(alloc.allocate_frames(nz(2), nz(1), Some(limit)).is_err());
  }
  assert_eq!(alloc.unallocated_frames(), 130);
  let run = alloc
    .allocate_frames(nz(2), nz(1), page(3).checked_sub(1))
    .unwrap();
  assert_eq!(run.region().end(), page(3));
}

#[test]
fn freeing_across_bitmap_words_preserves_neighbors() {
  let (builder, page) = ram();
  let (map, layout) = pmm::prepare(builder.finalize());
  // SAFETY: The fresh metadata page is exclusively owned and permanently backed.
  let mut alloc = unsafe { pmm::init(&map, layout) };
  let first = alloc.allocate_frame().unwrap();
  let run = alloc
    .allocate_frames(nz(128), nz(1), Some(PhysAddr::new(u64::MAX)))
    .unwrap();
  let last = alloc.allocate_frame().unwrap();
  assert_eq!(alloc.unallocated_frames(), 0);
  alloc.free_frames(run).unwrap();
  assert_eq!(alloc.allocated_frames(), 2);
  let again = alloc.allocate_frames(nz(128), nz(1), None).unwrap();
  assert_eq!(
    again.region(),
    MemoryRegion::new(page(2), page(130)).unwrap()
  );
  alloc.free_frames(again).unwrap();
  alloc.free_frame(first).unwrap();
  alloc.free_frame(last).unwrap();
  assert_eq!(alloc.unallocated_frames(), 130);
}
