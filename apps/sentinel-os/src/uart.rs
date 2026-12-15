use core::{
  fmt,
  ptr::{read_volatile, write_volatile},
};

const UART_BASE: usize = 0x0900_0000;

const UARTDR: usize = UART_BASE + 0x00;
const UARTFR: usize = UART_BASE + 0x18;
const UARTIBRD: usize = UART_BASE + 0x24;
const UARTFBRD: usize = UART_BASE + 0x28;
const UARTLCR_H: usize = UART_BASE + 0x2C;
const UARTCR: usize = UART_BASE + 0x30;
const UARTIMSC: usize = UART_BASE + 0x38;
const UARTICR: usize = UART_BASE + 0x44;

const FR_TXFF: u32 = 1 << 5;

pub fn init() {
  unsafe {
    // Disable UART during configuration.
    write_volatile(UARTCR as *mut u32, 0);

    // Disable and clear interrupts.
    write_volatile(UARTIMSC as *mut u32, 0);
    write_volatile(UARTICR as *mut u32, 0x7FF);

    // 115200 baud with a 24 MHz input clock.
    write_volatile(UARTIBRD as *mut u32, 13);
    write_volatile(UARTFBRD as *mut u32, 1);

    // 8 data bits, FIFO enabled, no parity,
    // one stop bit.
    write_volatile(UARTLCR_H as *mut u32, (0b11 << 5) | (1 << 4));

    // Enable UART, transmitter and receiver.
    write_volatile(UARTCR as *mut u32, (1 << 0) | (1 << 8) | (1 << 9));
  }
}

pub fn write_byte(byte: u8) {
  unsafe {
    while read_volatile(UARTFR as *const u32) & FR_TXFF != 0 {
      core::hint::spin_loop();
    }

    write_volatile(UARTDR as *mut u32, byte as u32);
  }
}

pub fn write_str(s: &str) {
  for byte in s.bytes() {
    if byte == b'\n' {
      write_byte(b'\r');
    }

    write_byte(byte);
  }
}

struct UartWriter;

impl fmt::Write for UartWriter {
  fn write_str(&mut self, s: &str) -> fmt::Result {
    write_str(s);

    Ok(())
  }
}

pub fn _print(args: fmt::Arguments<'_>) {
  use core::fmt::Write;

  let _ = UartWriter.write_fmt(args);
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::uart::_print(
            core::format_args!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! println {
  () => {
    $crate::print!("\n")
  };

  ($($arg:tt)*) => {
    $crate::print!(
      "{}\n",
      core::format_args!($($arg)*)
    )
  };
}
