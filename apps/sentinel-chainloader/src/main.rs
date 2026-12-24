#![no_std]
#![no_main]

mod loader;
mod platform;
mod protocol;
mod uart;

use core::arch::global_asm;
use core::panic::PanicInfo;

use crate::uart::read_byte;

global_asm!(include_str!("boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  uart::init();
  println!("Sentinel chainloader ready on {}", platform::NAME);

  loop {
    let byte = read_byte();
    println!("Read byte from UART: {}", byte as char)
  }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
