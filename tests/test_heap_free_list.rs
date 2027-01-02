use core::ops::Range;

use pretty_assertions::assert_eq;

use crate::memory::{
  address::{MemoryAddress, VirtAddr},
  heap::free_list::{BLOCK_ALIGN, FreeList, FreeListStats, MIN_BLOCK_SIZE},
};

fn with_list(test: impl FnOnce(&mut FreeList, Range<usize>)) {
  let mut storage = [0usize; 16];
  let capacity = size_of_val(&storage);
  let base = storage.as_mut_ptr().expose_provenance();
  // SAFETY: The test owns this aligned span until the list is discarded.
  let mut list = unsafe { FreeList::initialize(VirtAddr::new(base), capacity) };
  test(&mut list, base..base + capacity);
}

#[test]
fn taking_and_reinserting_a_range_restores_the_free_block() {
  with_list(|list, whole| {
    let baseline = FreeListStats {
      free_bytes: whole.len(),
      free_blocks: 1,
      largest_free_block: whole.len(),
    };
    assert_eq!(list.stats(), baseline);

    let middle = whole.start + MIN_BLOCK_SIZE..whole.end - 2 * MIN_BLOCK_SIZE;
    assert_eq!(
      list.take(|range| {
        assert_eq!(range, whole);
        Some((middle.clone(), middle.clone()))
      }),
      Some(middle.clone())
    );

    let mut fragments = Vec::new();
    list.take::<()>(|range| {
      fragments.push(range);
      None
    });
    assert_eq!(
      fragments,
      [whole.start..middle.start, middle.end..whole.end]
    );
    assert_eq!(
      list.stats(),
      FreeListStats {
        free_bytes: 3 * MIN_BLOCK_SIZE,
        free_blocks: 2,
        largest_free_block: 2 * MIN_BLOCK_SIZE,
      }
    );

    // SAFETY: The removed range is unused, and list operations initialized all linked headers.
    unsafe {
      list.insert(middle);
      assert!(list.validate());
    }
    assert_eq!(list.stats(), baseline);
    assert_eq!(list.take(|range| Some((range.clone(), range))), Some(whole));
    assert!(list.is_empty());
    assert_eq!(list.stats(), FreeListStats::default());
  });
}

#[test]
fn validation_rejects_invalid_extents_and_links() {
  with_list(|list, whole| {
    for (size, next) in [
      (0, None),
      (usize::MAX, None),
      (whole.len() + BLOCK_ALIGN, None),
      (MIN_BLOCK_SIZE, Some(0)),
      (2 * MIN_BLOCK_SIZE, Some(MIN_BLOCK_SIZE)),
      (MIN_BLOCK_SIZE, Some(MIN_BLOCK_SIZE)),
      (MIN_BLOCK_SIZE, Some(2 * MIN_BLOCK_SIZE + 1)),
      (MIN_BLOCK_SIZE, Some(whole.len())),
    ] {
      // SAFETY: The head points to writable storage for a header. Each malformed
      // link is rejected before the validator reads from it.
      unsafe {
        list.overwrite_head(size, next);
        assert!(!list.validate());
      }
    }
  });
}
