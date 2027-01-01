mod bitmap;
mod layout;

use crate::memory::{map::MemoryMap, pmm::layout::PmmLayout};

#[expect(dead_code, reason = "will be used in PMM initialization")]
fn prepare(memory_map: MemoryMap) -> (MemoryMap, PmmLayout) {
  layout::prepare(memory_map)
    .expect("PMM initialization requires a valid reserved region of memory")
}
