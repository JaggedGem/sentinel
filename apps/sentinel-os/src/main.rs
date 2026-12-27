#![no_std]
#![no_main]

mod arch;
mod console;
mod drivers;
#[cfg(feature = "rpi3")]
mod firmware;
mod platform;
mod shell;
mod sync;
mod time;

use core::arch::global_asm;
use core::panic::PanicInfo;
use drivers::uart;

#[cfg(feature = "rpi3")]
use crate::drivers::bcm2835_pm::Watchdog;
use crate::{
  arch::aarch64::{cpu, exceptions, timer},
  platform::interrupts::init_interrupts,
  shell::Shell,
  time::Clock,
};

global_asm!(include_str!("arch/aarch64/boot.s"));

#[cfg(feature = "rpi3")]
const WATCHDOG_TIMEOUT_MILLIS: u32 = 10_000;

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  exceptions::disable_irq();
  uart::init();

  unsafe {
    exceptions::init();
  }

  let clock = Clock::new();

  // todo: enable the watchdog and handle edge cases
  #[cfg(feature = "rpi3")]
  let mut watchdog = Watchdog::new(WATCHDOG_TIMEOUT_MILLIS).expect("Invalid watchdog timeout");

  timer::disable();

  init_interrupts();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}\n\n", env!("CARGO_PKG_VERSION"));
  println!("Timer frequency: {} Hz", clock.frequency());

  let mut shell = Shell::new(
    &clock,
    #[cfg(feature = "rpi3")]
    &mut watchdog,
  );

  shell.run();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  cpu::mask_exceptions();

  println!("\nKERNEL PANIC: {}", info);
  uart::flush();

  cpu::halt()
}
