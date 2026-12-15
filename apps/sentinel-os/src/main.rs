#![no_std]
#![no_main]

mod arch;
mod console;
mod drivers;
mod platform;
mod shell;

use core::arch::global_asm;
use core::panic::PanicInfo;
use drivers::uart;

use crate::arch::aarch64::{cpu, exceptions};

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  unsafe {
    exceptions::init();
  }

  uart::init();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}\n\n", env!("CARGO_PKG_VERSION"));

  shell::run();

  cpu::halt()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
