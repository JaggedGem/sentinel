use core::arch::asm;

use crate::protocol;

const KERNEL_LOAD_ADDRESS: usize = 0x0008_0000;
const CHAINLOADER_ADDRESS: usize = 0x0200_0000;

pub fn is_valid_kernel_size(size: u64) -> bool {
  size != 0 && size <= (CHAINLOADER_ADDRESS - KERNEL_LOAD_ADDRESS) as u64
}

pub fn load_kernel(size: usize) {
  assert!(is_valid_kernel_size(size as u64));

  unsafe {
    protocol::receive_payload(KERNEL_LOAD_ADDRESS, size);
  }
}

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
