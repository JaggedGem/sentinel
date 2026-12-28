#![no_std]
#![no_main]

mod arch;
mod console;
mod drivers;
#[cfg(feature = "rpi3")]
mod firmware;
mod memory;
mod platform;
mod shell;
mod sync;
mod time;

use core::arch::global_asm;
use core::panic::PanicInfo;
use drivers::uart;

#[cfg(feature = "rpi3")]
use crate::platform::watchdog;

use crate::{
  arch::aarch64::{cpu, exceptions, timer},
  platform::interrupts::init_interrupts,
  shell::Shell,
  time::Clock,
};

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  exceptions::disable_irq();
  uart::init();

  unsafe {
    exceptions::init();
  }

  let clock = Clock::new();

  timer::disable();

  init_interrupts();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}\n\n", env!("CARGO_PKG_VERSION"));
  println!("Timer frequency: {} Hz", clock.frequency());

  #[cfg(feature = "rpi3")]
  watchdog::init(&clock);

  let mut shell = Shell::new(&clock);

  shell.run();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  cpu::mask_exceptions();

  println!("\nKERNEL PANIC: {}", info);
  uart::flush();

  cpu::halt()
}
