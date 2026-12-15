#![no_std]
#![no_main]

mod console;
mod drivers;
mod platform;

use core::arch::global_asm;
use core::panic::PanicInfo;
use drivers::uart;

use crate::console::read_line;

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  uart::init();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}", env!("CARGO_PKG_VERSION"));

  loop {
    let mut buf = [0u8; 128];

    let written = read_line(&mut buf);

    println!("Received user input: ");

    for char in buf.iter().take(written) {
      print!("{}", *char as char)
    }

    println!()
  }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
