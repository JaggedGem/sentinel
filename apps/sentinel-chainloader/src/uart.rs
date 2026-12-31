//! PL011 universal asynchronous receiver/transmitter (UART). TX sends bytes and RX receives
//! them. Both directions use polling.
//!
//! References
//! - [BCM2835 §13, UART registers and interrupts](https://datasheets.raspberrypi.com/bcm2835/bcm2835-peripherals.pdf#page=175)
//! - [Serial framing and wiring](../../../README.md#connect-the-serial-adapter)

use sentinel_bitops::{BitOps, bit_mask, field_mask};

use core::{
  fmt,
  ptr::{read_volatile, write_volatile},
};

use crate::platform::{self, UART_CLOCK_HZ, mmio::UART_BASE};

// DR holds data and FR holds flags. IBRD and FBRD are the integer and
// fractional baud divisors. LCR_H sets line format and CR enables the port.
// IMSC masks interrupts and ICR clears them. TXFF means transmit FIFO full,
// RXFE means receive FIFO empty. FIFO means first in, first out.
const UARTDR: usize = UART_BASE;
const UARTFR: usize = UART_BASE + 0x18;
const UARTIBRD: usize = UART_BASE + 0x24;
const UARTFBRD: usize = UART_BASE + 0x28;
const UARTLCR_H: usize = UART_BASE + 0x2C;
const UARTCR: usize = UART_BASE + 0x30;
const UARTIMSC: usize = UART_BASE + 0x38;
const UARTICR: usize = UART_BASE + 0x44;

const FR_TXFF: u32 = bit_mask!(u32, 5);
const FR_RXFE: u32 = bit_mask!(u32, 4);
const FR_BUSY: u32 = bit_mask!(u32, 3);

const ICR_ALL: u32 = field_mask!(u32, 0, 11);
const LCR_H_WORD_LENGTH_8: u32 = field_mask!(u32, 5, 2);
const LCR_H_FIFO_ENABLE: u32 = bit_mask!(u32, 4);
const CR_UART_ENABLE: u32 = bit_mask!(u32, 0);
const CR_TX_RX_ENABLE: u32 = field_mask!(u32, 8, 2);

const BAUD_RATE: u32 = 115_200;

// The PL011 samples at 16 times the baud rate. Scale the divisor by 64
// for its six fractional bits and round to the nearest 1/64 before splitting.
const BAUD_DIVISOR: u32 = (UART_CLOCK_HZ * 4 + BAUD_RATE / 2) / BAUD_RATE;

const INTEGER_DIVISOR: u32 = BAUD_DIVISOR / 64;
const FRACTIONAL_DIVISOR: u32 = BAUD_DIVISOR % 64;

pub fn init() {
  unsafe {
    // Disable UART.
    write_volatile(UARTCR as *mut u32, 0);

    // Wait for any ongoing transmission to finish.
    while read_volatile(UARTFR as *const u32).has_any(FR_BUSY) {
      core::hint::spin_loop();
    }

    // Configure platform-specific GPIO pins.
    platform::init_uart_pins();

    // Disable and clear interrupts.
    write_volatile(UARTIMSC as *mut u32, 0);
    write_volatile(UARTICR as *mut u32, ICR_ALL);

    // Configure baud rate.
    write_volatile(UARTIBRD as *mut u32, INTEGER_DIVISOR);

    write_volatile(UARTFBRD as *mut u32, FRACTIONAL_DIVISOR);

    // 8N1 means eight data bits, no parity and one stop bit. Enable the FIFO.
    write_volatile(
      UARTLCR_H as *mut u32,
      LCR_H_WORD_LENGTH_8 | LCR_H_FIFO_ENABLE,
    );

    // Enable UART, TX and RX.
    write_volatile(UARTCR as *mut u32, CR_UART_ENABLE | CR_TX_RX_ENABLE);
  }
}

pub fn flush() {
  unsafe {
    while read_volatile(UARTFR as *const u32).has_any(FR_BUSY) {
      core::hint::spin_loop();
    }
  }
}

pub fn read_byte() -> u8 {
  unsafe {
    while read_volatile(UARTFR as *const u32).has_any(FR_RXFE) {
      core::hint::spin_loop();
    }

    read_volatile(UARTDR as *const u32) as u8
  }
}

pub fn write_byte(byte: u8) {
  unsafe {
    while read_volatile(UARTFR as *const u32).has_any(FR_TXFF) {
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

#[macro_export]
macro_rules! format {
    ($arg:tt) => {
      $crate::format!(
      "{}\n",
      core::format_args!($($arg)*)
    )
    };
}
