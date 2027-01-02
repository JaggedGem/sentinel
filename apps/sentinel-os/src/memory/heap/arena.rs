#![expect(dead_code, reason = "will be used for heap allocations")]

use core::num::NonZeroUsize;

use crate::memory::{
  address::{MemoryAddress, PhysAddr, VirtAddr},
  pmm::{self, AllocatedFrameRun, FrameAllocatorError},
  region::MemoryRegion,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapInitError {
  FailedFrameAllocation(FrameAllocatorError),
  AlreadyInitialized,
}

impl From<FrameAllocatorError> for HeapInitError {
  fn from(value: FrameAllocatorError) -> Self {
    Self::FailedFrameAllocation(value)
  }
}

pub struct HeapArena {
  backing: AllocatedFrameRun,
  start: VirtAddr,
}

impl HeapArena {
  pub(super) fn reserve(frame_count: NonZeroUsize) -> Result<Self, HeapInitError> {
    let allocation = pmm::allocate_frames(frame_count, NonZeroUsize::new(1).unwrap(), None)?;
    let start = allocation.start_frame().start_address().addr();
    let start = VirtAddr::new(start as usize);

    Ok(Self {
      backing: allocation,
      start,
    })
  }

  pub(super) fn start(&self) -> VirtAddr {
    self.start
  }

  pub(super) fn end(&self) -> VirtAddr {
    let addr = self.backing.region().end().addr();
    VirtAddr::new(addr as usize)
  }

  pub(super) fn size(&self) -> usize {
    self.backing.size()
  }

  pub(super) fn physical_region(&self) -> MemoryRegion {
    self.backing.region()
  }

  pub(super) fn contains(&self, addr: VirtAddr) -> bool {
    let addr = addr.addr() as u64;
    self.backing.region().contains(PhysAddr::new(addr))
  }
}
