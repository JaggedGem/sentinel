use core::ptr::write_volatile;

use crate::uart::read_byte;

pub fn receive_kernel_size() -> u64 {
  let mut bytes = [0u8; 8];
  for byte in &mut bytes {
    *byte = read_byte();
  }

  u64::from_le_bytes(bytes)
}

pub unsafe fn receive_payload(load_address: usize, size: usize) {
  for i in 0..size {
    unsafe { write_volatile((load_address + i) as *mut u8, read_byte()) };
  }
}
