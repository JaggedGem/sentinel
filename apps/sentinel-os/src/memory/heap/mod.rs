#![expect(dead_code, reason = "will be used for the heap allocator")]

mod arena;

use core::num::NonZeroUsize;

use sentinel_layout::PAGE_SIZE;

use crate::{
  memory::{address::VirtAddr, heap::arena::HeapArena, region::MemoryRegion},
  sync::critical_section::IrqMutex,
};

static ARENA: IrqMutex<Option<HeapArena>> = IrqMutex::new(None);

// 1 MiB in bytes
const HEAP_ARENA_SIZE: usize = 1024 * 1024;
const _: () = assert!(HEAP_ARENA_SIZE.is_multiple_of(PAGE_SIZE));

pub fn init() {
  ARENA.with(|entry| {
    if entry.is_some() {
      panic!("The heap arena must be initialized only once");
    }

    let frame_count = HEAP_ARENA_SIZE / PAGE_SIZE;
    *entry = Some(
      HeapArena::reserve(NonZeroUsize::new(frame_count).expect("Heap size must not be zero"))
        .expect("Heap arena initialization must be successful"),
    );
  })
}

fn with_arena<R>(operation: impl FnOnce(&mut HeapArena) -> R) -> R {
  ARENA.with(|var| {
    let arena = var
      .as_mut()
      .expect("The heap arena must be initialized before interactions with it");
    operation(arena)
  })
}

pub fn is_initialized() -> bool {
  ARENA.with(|entry| entry.is_some())
}

#[derive(Debug, Clone, Copy)]
pub struct HeapInfo {
  pub base: VirtAddr,
  pub capacity: usize,
  pub backing: MemoryRegion,
}

pub fn info() -> HeapInfo {
  with_arena(|arena| HeapInfo {
    base: arena.start(),
    capacity: arena.size(),
    backing: arena.physical_region(),
  })
}
