use crate::drivers::uart;

pub fn read_line(buffer: &mut [u8]) -> usize {
  let mut len = 0;

  loop {
    let byte = uart::read_byte();

    match byte {
      b'\r' | b'\n' => {
        uart::write_byte(b'\r');
        uart::write_byte(b'\n');

        return len;
      }

      0x08 | 0x7F => {
        if len > 0 {
          len -= 1;

          uart::write_byte(0x08);
          uart::write_byte(b' ');
          uart::write_byte(0x08);
        }
      }

      0x20..=0x7E if len < buffer.len() => {
        buffer[len] = byte;
        len += 1;

        uart::write_byte(byte);
      }

      _ => {}
    }
  }
}
