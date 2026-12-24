use crate::uart::read_byte;

pub fn receive_kernel_size() -> u64 {
  let mut bytes = [0u8; 8];
  for byte in &mut bytes {
    *byte = read_byte();
  }

  u64::from_le_bytes(bytes)
}

pub fn receive_payload(buffer: &mut [u8]) {
  for byte in buffer {
    *byte = read_byte();
  }
}
