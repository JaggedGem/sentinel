//! Read an eight-byte little-endian byte count followed, after OK, by exactly that many raw
//! bytes.
//!
//! References
//! - [Host encoder and transfer sequence](../../../tools/sentinel-deploy/src/protocol.rs#L20)

use core::ptr::write_volatile;

use crate::uart::read_byte;

pub fn receive_kernel_size() -> u64 {
  let mut bytes = [0u8; 8];
  for byte in &mut bytes {
    *byte = read_byte();
  }

  u64::from_le_bytes(bytes)
}

/// Receive a payload without interpreting line endings or control bytes.
///
/// # Safety
/// The caller must exclusively own the writable range starting at load_address
/// for size bytes. The range must fit in memory and exclude the running loader.
pub unsafe fn receive_payload(load_address: usize, size: usize) {
  for i in 0..size {
    unsafe { write_volatile((load_address + i) as *mut u8, read_byte()) };
  }
}
