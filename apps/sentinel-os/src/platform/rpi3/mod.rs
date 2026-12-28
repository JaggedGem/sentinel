pub mod hardware;
pub mod interrupts;
pub mod memory;
pub mod power;
pub mod revision;
pub mod watchdog;

use core::ptr::{read_volatile, write_volatile};

pub const NAME: &str = "Raspberry Pi 3B+";
pub const INTERRUPT_CONTROLLER: &str = "BCM2835/BCM2836";
pub const POWER_MANAGEMENT: &str = "BCM2835 watchdog";

pub const PERIPHERAL_BASE: usize = 0x3F00_0000;

pub const UART_BASE: usize = PERIPHERAL_BASE + 0x0020_1000;
pub const UART_CLOCK_HZ: u32 = 48_000_000;

pub const GPIO_BASE: usize = PERIPHERAL_BASE + 0x0020_0000;

const MAILBOX_BASE: usize = PERIPHERAL_BASE + 0x0000_b880;
const VIDEOCORE_RAM_ALIAS: u32 = 0xc000_0000;

const GPFSEL1: usize = GPIO_BASE + 0x04;
const GPPUD: usize = GPIO_BASE + 0x94;
const GPPUDCLK0: usize = GPIO_BASE + 0x98;

const SYSTEM_TIMER_CLO: usize = PERIPHERAL_BASE + 0x3004;

fn delay_us(us: u32) {
  let start = unsafe { read_volatile(SYSTEM_TIMER_CLO as *const u32) };

  loop {
    let now = unsafe { read_volatile(SYSTEM_TIMER_CLO as *const u32) };

    if now.wrapping_sub(start) >= us {
      break;
    }

    core::hint::spin_loop();
  }
}

pub fn init_uart_pins() {
  unsafe {
    let mut selector = read_volatile(GPFSEL1 as *const u32);

    // Clear the function selection for GPIO 14 and 15.
    selector &= !((0b111 << 12) | (0b111 << 15));

    // Set both pins to alternate function 0.
    selector |= (0b100 << 12) | (0b100 << 15);

    write_volatile(GPFSEL1 as *mut u32, selector);

    // Disable internal pull-up/down resistors.
    write_volatile(GPPUD as *mut u32, 0);
    delay_us(10);

    write_volatile(GPPUDCLK0 as *mut u32, (1 << 14) | (1 << 15));

    delay_us(10);

    write_volatile(GPPUD as *mut u32, 0);
    write_volatile(GPPUDCLK0 as *mut u32, 0);
  }
}
