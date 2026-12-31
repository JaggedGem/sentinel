#![allow(dead_code)]

//! Memory management unit (MMU) translation geometry. Virtual addresses (VA) and physical
//! addresses (PA) each use a 32-bit window in this kernel.
//!
//! References
//! - [Arm Memory management §7, translation granules and block sizes](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=18)
//! - [Address bounds](address.rs#L31)

use sentinel_bitops::bit_mask;

use crate::{arch::aarch64::mmu::pool::TranslationTablePool, sync::static_cell::StaticCell};

mod address;
mod descriptor;
mod mapper;
mod pool;
mod table;
#[cfg(test)]
mod tests;

const L2_BLOCK_SIZE: usize = bit_mask!(usize, 21);

const VA_BITS: u32 = 32;
const VA_SPACE_SIZE: u64 = 1u64 << VA_BITS;
const VA_MAX: u64 = VA_SPACE_SIZE - 1;

const PA_BITS: u32 = 32;
const PA_SPACE_SIZE: u64 = 1u64 << PA_BITS;

const TABLE_POOL_CAPACITY: usize = 32;
const _: () = assert!(TABLE_POOL_CAPACITY > 0);

static TABLE_POOL: StaticCell<TranslationTablePool<TABLE_POOL_CAPACITY>> =
  StaticCell::new(TranslationTablePool::empty());

/// Initializes the translation table pool by allocating the root table.
///
/// # Safety
///
/// Must be called exclusively by the boot core with interrupts disabled
/// before the MMU is enabled.
/// No concurrent calls from any other execution contexts are permitted.
///
/// # Panics
///
/// Panics if the MMU state has already been acquired
/// or the root table allocation fails.
pub unsafe fn init() {
  let pool = unsafe {
    TABLE_POOL
      .take()
      .expect("The MMU init function should have sole ownership of the state")
  };

  #[expect(
    unused_variables,
    reason = "Root table will be used to construct the translation hierarchy"
  )]
  let root = pool
    .allocate()
    .expect("The pool must have space for the root table");
}
