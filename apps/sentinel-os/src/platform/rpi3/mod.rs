//! Select alternate function 0 on general-purpose input/output (GPIO) pins 14 and 15 for
//! serial transmit and receive.
//!
//! References
//! - [BCM2835 §6, pin functions and pull control](https://datasheets.raspberrypi.com/bcm2835/bcm2835-peripherals.pdf#page=89)
//! - [BCM2835 §12, system timer](https://datasheets.raspberrypi.com/bcm2835/bcm2835-peripherals.pdf#page=172)

pub mod hardware;
pub mod interrupts;
pub mod memory;
pub mod mmio;
pub mod power;
pub mod revision;
pub mod watchdog;

use sentinel_bitops::{BitField, BitOps, field_mask};

use core::ptr::{read_volatile, write_volatile};

use self::mmio::{GPIO_BASE, SYSTEM_TIMER_BASE};

const GPFSEL1_GPIO14: BitField = BitField::new(12, 3);
const GPFSEL1_GPIO15: BitField = BitField::new(15, 3);
const GPIO_ALT0: u32 = 0b100;
const UART_PULL_CLOCK_MASK: u32 = field_mask!(u32, 14, 2);

pub const NAME: &str = "Raspberry Pi 3B+";
pub const INTERRUPT_CONTROLLER: &str = "BCM2835/BCM2836";
pub const POWER_MANAGEMENT: &str = "BCM2835 watchdog";

pub const UART_CLOCK_HZ: u32 = 48_000_000;

const VIDEOCORE_RAM_ALIAS: u32 = 0xc000_0000;

// GPFSEL1 selects pin functions. GPPUD chooses the pull mode and
// GPPUDCLK0 clocks that setting into the selected pins.
const GPFSEL1: usize = GPIO_BASE + 0x04;
const GPPUD: usize = GPIO_BASE + 0x94;
const GPPUDCLK0: usize = GPIO_BASE + 0x98;

const SYSTEM_TIMER_CLO: usize = SYSTEM_TIMER_BASE + 0x04;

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

    // Set GPIO 14 and 15 to alternate function 0.
    selector.set_field::<{ GPFSEL1_GPIO14.offset }, { GPFSEL1_GPIO14.width }>(GPIO_ALT0);
    selector.set_field::<{ GPFSEL1_GPIO15.offset }, { GPFSEL1_GPIO15.width }>(GPIO_ALT0);

    write_volatile(GPFSEL1 as *mut u32, selector);

    // Disable internal pull-up/down resistors.
    write_volatile(GPPUD as *mut u32, 0);
    delay_us(10);

    write_volatile(GPPUDCLK0 as *mut u32, UART_PULL_CLOCK_MASK);

    delay_us(10);

    write_volatile(GPPUD as *mut u32, 0);
    write_volatile(GPPUDCLK0 as *mut u32, 0);
  }
}
