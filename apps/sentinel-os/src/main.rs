#![no_std]
#![no_main]

mod platform;
mod uart;

use core::arch::global_asm;
use core::panic::PanicInfo;

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  uart::init();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}", env!("CARGO_PKG_VERSION"));

  loop {
    core::hint::spin_loop();
  }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
