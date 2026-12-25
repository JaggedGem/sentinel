use core::{
  fmt,
  ptr::{read_volatile, write_volatile},
};

use crate::platform::{self, UART_BASE, UART_CLOCK_HZ};

const UARTDR: usize = UART_BASE;
const UARTFR: usize = UART_BASE + 0x18;
const UARTIBRD: usize = UART_BASE + 0x24;
const UARTFBRD: usize = UART_BASE + 0x28;
const UARTLCR_H: usize = UART_BASE + 0x2C;
const UARTCR: usize = UART_BASE + 0x30;
#[cfg(feature = "qemu-virt")]
const UARTIFLS: usize = UART_BASE + 0x34;
const UARTIMSC: usize = UART_BASE + 0x38;
const UARTICR: usize = UART_BASE + 0x44;

const FR_TXFF: u32 = 1 << 5;
const FR_RXFE: u32 = 1 << 4;
const FR_BUSY: u32 = 1 << 3;

const BAUD_RATE: u32 = 115_200;

const BAUD_DIVISOR: u32 = (UART_CLOCK_HZ * 4 + BAUD_RATE / 2) / BAUD_RATE;

const INTEGER_DIVISOR: u32 = BAUD_DIVISOR / 64;
const FRACTIONAL_DIVISOR: u32 = BAUD_DIVISOR % 64;

pub fn init() {
  unsafe {
    // Disable UART.
    write_volatile(UARTCR as *mut u32, 0);

    // Wait for any ongoing transmission to finish.
    while read_volatile(UARTFR as *const u32) & (1 << 3) != 0 {
      core::hint::spin_loop();
    }

    // Configure platform-specific GPIO pins.
    platform::init_uart_pins();

    // Disable and clear interrupts.
    write_volatile(UARTIMSC as *mut u32, 0);
    write_volatile(UARTICR as *mut u32, 0x7FF);

    // RX watermark at 1/8 of the FIFO and TX watermark at 1/2.
    #[cfg(feature = "qemu-virt")]
    write_volatile(UARTIFLS as *mut u32, 0b010);

    // Configure baud rate.
    write_volatile(UARTIBRD as *mut u32, INTEGER_DIVISOR);

    write_volatile(UARTFBRD as *mut u32, FRACTIONAL_DIVISOR);

    // 8N1, FIFO enabled.
    write_volatile(UARTLCR_H as *mut u32, (0b11 << 5) | (1 << 4));

    // Enable UART, TX and RX.
    write_volatile(UARTCR as *mut u32, (1 << 0) | (1 << 8) | (1 << 9));
  }
}

pub fn flush() {
  unsafe {
    while read_volatile(UARTFR as *const u32) & FR_BUSY != 0 {
      core::hint::spin_loop();
    }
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

#[macro_export]
macro_rules! format {
    ($arg:tt) => {
      $crate::format!(
      "{}\n",
      core::format_args!($($arg)*)
    )
    };
}

#[cfg(feature = "rpi3")]
pub fn read_byte() -> u8 {
  unsafe {
    while read_volatile(UARTFR as *const u32) & FR_RXFE != 0 {
      core::hint::spin_loop();
    }

    read_volatile(UARTDR as *const u32) as u8
  }
}

#[cfg(feature = "qemu-virt")]
pub use rx::{enable_rx_interrupts, handle_interrupt, rx_stats, try_read};

#[cfg(feature = "qemu-virt")]
pub fn read_byte() -> u8 {
  crate::sync::wait::wait_for(try_read)
}

#[cfg(feature = "qemu-virt")]
mod rx {
  use super::{
    FR_RXFE, UART_BASE, UARTDR, UARTFR, UARTICR, UARTIMSC, read_volatile, write_volatile,
  };
  use crate::sync::{critical_section::IrqMutex, ring_buffer::RingBuffer};

  const UARTMIS: usize = UART_BASE + 0x40;

  const RX_INTERRUPT: u32 = 1 << 4;
  const RX_TIMEOUT_INTERRUPT: u32 = 1 << 6;
  const ERROR_INTERRUPTS: u32 = 0b1111 << 7;
  const OVERRUN_INTERRUPT: u32 = 1 << 10;
  const DR_INVALID_BYTE: u32 = 0b111 << 8; // Framing, parity or break.
  const RX_INTERRUPTS: u32 = RX_INTERRUPT | RX_TIMEOUT_INTERRUPT | ERROR_INTERRUPTS;

  const RX_CAPACITY: usize = 256;
  const FIFO_DEPTH: usize = 32;

  #[derive(Clone, Copy)]
  pub struct RxStats {
    pub dropped_bytes: u64,
    pub invalid_bytes: u64,
    pub overrun_events: u64,
  }

  struct ReceiveState {
    fifo: RingBuffer<RX_CAPACITY>,
    stats: RxStats,
  }

  static RX: IrqMutex<ReceiveState> = IrqMutex::new(ReceiveState {
    fifo: RingBuffer::new(),
    stats: RxStats {
      dropped_bytes: 0,
      invalid_bytes: 0,
      overrun_events: 0,
    },
  });

  pub fn enable_rx_interrupts() {
    unsafe { write_volatile(UARTIMSC as *mut u32, RX_INTERRUPTS) };
  }

  pub fn handle_interrupt() {
    // MIS reports the enabled subset of RIS. TX and modem IRQs stay masked.
    let status = unsafe { read_volatile(UARTMIS as *const u32) } & RX_INTERRUPTS;
    if status == 0 {
      return;
    }

    RX.with(|rx| {
      let errors = status & ERROR_INTERRUPTS;
      if errors != 0 {
        if errors & OVERRUN_INTERRUPT != 0 {
          rx.stats.overrun_events = rx.stats.overrun_events.saturating_add(1);
        }
        unsafe { write_volatile(UARTICR as *mut u32, errors) };
      }

      // Reading below the watermark clears RX. Reading to empty clears RT.
      // Leave new arrivals to assert their own IRQ if this batch reaches its limit.
      for _ in 0..FIFO_DEPTH {
        if unsafe { read_volatile(UARTFR as *const u32) } & FR_RXFE != 0 {
          break;
        }

        let data = unsafe { read_volatile(UARTDR as *const u32) };
        if data & DR_INVALID_BYTE != 0 {
          rx.stats.invalid_bytes = rx.stats.invalid_bytes.saturating_add(1);
        } else if rx.fifo.try_push(data as u8).is_err() {
          rx.stats.dropped_bytes = rx.stats.dropped_bytes.saturating_add(1);
        }
      }
    });
  }

  pub fn try_read() -> Option<u8> {
    RX.with(|rx| rx.fifo.try_pop())
  }

  pub fn rx_stats() -> RxStats {
    RX.with(|rx| rx.stats)
  }
}
