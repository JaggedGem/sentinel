use core::{num::NonZeroUsize, ops::Range, ptr::with_exposed_provenance_mut};

use crate::memory::address::{MemoryAddress, VirtAddr};

pub(crate) const MIN_BLOCK_SIZE: usize = size_of::<FreeBlock>();
pub(crate) const BLOCK_ALIGN: usize = align_of::<FreeBlock>();

// Encode offset zero as one so None fits in the same word as an offset.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlockOffset(NonZeroUsize);

impl BlockOffset {
  fn new(offset: usize) -> Self {
    let offset = offset
      .checked_add(1)
      .and_then(NonZeroUsize::new)
      .expect("Free block offset must be representable");
    Self(offset)
  }

  fn offset(self) -> usize {
    self.0.get() - 1
  }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FreeBlock {
  size: usize,
  next: Option<BlockOffset>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct FreeListStats {
  pub(crate) free_bytes: usize,
  pub(crate) free_blocks: usize,
  pub(crate) largest_free_block: usize,
}

/// Address-ordered, coalesced free blocks with headers stored in the arena.
pub(crate) struct FreeList {
  base: VirtAddr,
  capacity: usize,
  head: Option<BlockOffset>,
}

impl FreeList {
  /// # Safety
  /// The full region must be mapped as writable memory and reserved for this
  /// list for as long as it is in use.
  pub(crate) unsafe fn initialize(base: VirtAddr, capacity: usize) -> Self {
    assert!(
      base.addr() != 0 && base.is_aligned(BLOCK_ALIGN) && base.checked_add(capacity).is_some(),
      "Invalid free list arena address"
    );

    let offset = BlockOffset::new(0);
    let mut list = Self {
      base,
      capacity,
      head: Some(offset),
    };

    // SAFETY: The arena is exclusively reserved for the list.
    unsafe {
      list.write_block(
        offset,
        FreeBlock {
          size: capacity,
          next: None,
        },
      );
    }
    // SAFETY: The initialized head is the only reachable header.
    debug_assert!(unsafe { list.validate() });

    list
  }

  fn head(&self) -> Option<BlockOffset> {
    self.head
  }

  pub(crate) fn is_empty(&self) -> bool {
    self.head.is_none()
  }

  pub(crate) fn capacity(&self) -> usize {
    self.capacity
  }

  pub(crate) fn stats(&self) -> FreeListStats {
    let mut stats = FreeListStats::default();
    let mut current = self.head();
    while let Some(offset) = current {
      // SAFETY: Current is the head or the next link from a free block.
      let block = unsafe { self.read_block(offset) };
      stats.free_bytes += block.size;
      stats.free_blocks += 1;
      stats.largest_free_block = stats.largest_free_block.max(block.size);
      current = block.next;
    }
    stats
  }

  fn block_end(&self, offset: BlockOffset, size: usize) -> Option<usize> {
    let start = offset.offset();
    if size < MIN_BLOCK_SIZE
      || !size.is_multiple_of(BLOCK_ALIGN)
      || !start.is_multiple_of(BLOCK_ALIGN)
    {
      return None;
    }

    let end = start.checked_add(size)?;
    (end <= self.capacity).then_some(end)
  }

  fn block_ptr(&self, offset: BlockOffset) -> Option<*mut FreeBlock> {
    self.block_end(offset, MIN_BLOCK_SIZE)?;
    Some(with_exposed_provenance_mut(
      self.base.addr() + offset.offset(),
    ))
  }

  /// # Safety
  /// The offset must identify an initialized free block header.
  unsafe fn read_block(&self, offset: BlockOffset) -> FreeBlock {
    let ptr = self.block_ptr(offset).expect("Invalid free block offset");
    // SAFETY: The caller supplies an initialized header and block_ptr checks its address.
    unsafe { ptr.read() }
  }

  /// # Safety
  /// The header must go in memory owned by the free list.
  unsafe fn write_block(&mut self, offset: BlockOffset, block: FreeBlock) {
    assert!(
      self.block_end(offset, block.size).is_some(),
      "Invalid free block extent"
    );
    let ptr = self.block_ptr(offset).expect("Invalid free block offset");
    // SAFETY: The caller owns the memory and the checked extent contains the header.
    unsafe { ptr.write(block) };
  }

  /// # Safety
  /// The predecessor, if any, must be a header currently owned by the list.
  unsafe fn replace_link(
    &mut self,
    predecessor: Option<(BlockOffset, FreeBlock)>,
    next: Option<BlockOffset>,
  ) {
    if let Some((offset, mut block)) = predecessor {
      block.next = next;
      // SAFETY: The predecessor is an existing free block.
      unsafe { self.write_block(offset, block) };
    } else {
      self.head = next;
    }
  }

  /// Visits free blocks in address order and removes the range selected by the caller.
  /// The callback receives and returns ranges of absolute virtual addresses.
  /// The selected span and any remaining fragments must fit whole free blocks.
  pub(crate) fn take<T>(
    &mut self,
    mut select: impl FnMut(Range<usize>) -> Option<(Range<usize>, T)>,
  ) -> Option<T> {
    let base = self.base.addr();
    let mut predecessor = None;
    let mut current = self.head();

    while let Some(offset) = current {
      // SAFETY: Current is the head or the next link from a free block.
      let block = unsafe { self.read_block(offset) };
      let block_start = base + offset.offset();
      let block_end = block_start + block.size;

      if let Some((range, value)) = select(block_start..block_end) {
        assert!(
          block_start <= range.start && range.start < range.end && range.end <= block_end,
          "Selected range exceeds the free block"
        );
        let prefix_size = range.start - block_start;
        let suffix_size = block_end - range.end;
        assert!(
          range.len() >= MIN_BLOCK_SIZE
            && range.start.is_multiple_of(BLOCK_ALIGN)
            && range.end.is_multiple_of(BLOCK_ALIGN)
            && (prefix_size == 0 || prefix_size >= MIN_BLOCK_SIZE)
            && (suffix_size == 0 || suffix_size >= MIN_BLOCK_SIZE),
          "Selected range must leave valid free blocks"
        );

        let mut next = block.next;
        if suffix_size != 0 {
          let suffix = BlockOffset::new(range.end - base);
          // SAFETY: The suffix lies within the original free block.
          unsafe {
            self.write_block(
              suffix,
              FreeBlock {
                size: suffix_size,
                next,
              },
            )
          };
          next = Some(suffix);
        }
        if prefix_size != 0 {
          // SAFETY: The prefix keeps the original header and lies before the removed range.
          unsafe {
            self.write_block(
              offset,
              FreeBlock {
                size: prefix_size,
                next,
              },
            )
          };
        } else {
          // SAFETY: The predecessor was visited before the current block.
          unsafe { self.replace_link(predecessor, next) };
        }

        return Some(value);
      }

      predecessor = Some((offset, block));
      current = block.next;
    }

    None
  }

  /// Inserts a range of virtual addresses and coalesces with adjacent free blocks.
  /// # Safety
  /// The range must have been returned to the list's exclusive ownership.
  pub(crate) unsafe fn insert(&mut self, range: Range<usize>) {
    let offset = BlockOffset::new(
      range
        .start
        .checked_sub(self.base.addr())
        .expect("Range lies below the free list arena"),
    );
    let size = range.len();
    let block_start = offset.offset();
    let block_end = self
      .block_end(offset, size)
      .expect("Invalid free block extent");

    let mut predecessor = None;
    let mut next = self.head();
    while let Some(current) = next.filter(|current| current.offset() < block_start) {
      // SAFETY: Current was linked from the head or an existing free block.
      let block = unsafe { self.read_block(current) };
      predecessor = Some((current, block));
      next = block.next;
    }

    let mut block = FreeBlock { size, next };
    if let Some(next) = next {
      assert!(
        block_end <= next.offset(),
        "Inserted range overlaps a free block"
      );
      if block_end == next.offset() {
        // SAFETY: The successor is an existing free block.
        let successor = unsafe { self.read_block(next) };
        block.size += successor.size;
        block.next = successor.next;
      }
    }

    if let Some((previous, preceding)) = predecessor {
      let previous_end = previous.offset() + preceding.size;
      assert!(
        previous_end <= block_start,
        "Inserted range overlaps a free block"
      );
      if previous_end == block_start {
        block.size += preceding.size;
        // SAFETY: The merged range consists of the returned range and adjacent free blocks.
        unsafe { self.write_block(previous, block) };
        return;
      }
    }

    // SAFETY: The list owns the returned range and the predecessor is an existing header.
    unsafe {
      self.write_block(offset, block);
      self.replace_link(predecessor, Some(offset));
    }
  }

  /// # Safety
  /// Any reachable header with an in-bounds, aligned address must be initialized.
  pub(crate) unsafe fn validate(&self) -> bool {
    if self.is_empty() {
      return true;
    }

    let mut current = self.head();
    while let Some(offset) = current {
      let Some(ptr) = self.block_ptr(offset) else {
        return false;
      };
      // SAFETY: List links point to initialized headers and the address was checked above.
      let block = unsafe { ptr.read() };
      let Some(end) = self.block_end(offset, block.size) else {
        return false;
      };
      if block.next.is_some_and(|next| next.offset() <= end) {
        return false;
      }
      current = block.next;
    }
    true
  }

  /// Overwrites the head header for malformed-list tests.
  /// # Safety
  /// The head must point to writable arena storage. The caller must restore a
  /// valid list before using operations that assume valid links and extents.
  #[cfg(test)]
  pub(crate) unsafe fn overwrite_head(&mut self, size: usize, next: Option<usize>) {
    let offset = self.head().expect("The list must have a head");
    let header = self.block_ptr(offset).expect("The head must be in bounds");
    // SAFETY: The caller supplies writable storage for the head header.
    unsafe {
      header.write(FreeBlock {
        size,
        next: next.map(BlockOffset::new),
      });
    }
  }
}
