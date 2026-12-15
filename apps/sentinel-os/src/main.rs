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

use crate::console::read_line;
use crate::shell::cmd;

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  uart::init();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}\n\n", env!("CARGO_PKG_VERSION"));

  loop {
    print!("sentinel> ");
    let mut buf = [0u8; 128];

    let written = read_line(&mut buf);

    let slice: &[u8] = &buf[..written];

    cmd(slice);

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
