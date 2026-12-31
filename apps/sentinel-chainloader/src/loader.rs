//! The kernel may occupy the gap up to the first byte of the relocated chainloader.
//!
//! References
//! - [Load addresses](../../../crates/sentinel-layout/constants.rs#L11)
//! - [Relocation loop](boot.s#L127)

#[cfg(target_os = "none")]
use core::arch::asm;

use sentinel_layout::{CHAINLOADER_ADDRESS, KERNEL_LOAD_ADDRESS};

use crate::protocol;

pub fn is_valid_kernel_size(size: u64) -> bool {
  size != 0 && size <= (CHAINLOADER_ADDRESS - KERNEL_LOAD_ADDRESS) as u64
}

pub fn load_kernel(size: usize) {
  assert!(is_valid_kernel_size(size as u64));

  unsafe {
    protocol::receive_payload(KERNEL_LOAD_ADDRESS, size);
  }
}

/// Transfer control directly to the first instruction of the received image.
///
/// # Safety
/// The load address must contain a complete executable AArch64 image ready
/// for the current exception level and cache state. The entry must never return.
#[cfg(target_os = "none")]
pub unsafe fn jump_to_kernel() -> ! {
  unsafe {
    asm!(
    "
    dsb sy
    isb

    br {address}
    ", 
      address = in(reg) KERNEL_LOAD_ADDRESS, options(noreturn)
    )
  }
}
