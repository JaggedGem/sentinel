#![no_std]
#![no_main]

mod loader;
mod platform;
mod protocol;
mod uart;

use core::arch::global_asm;
use core::panic::PanicInfo;

use crate::loader::is_valid_kernel_size;

global_asm!(include_str!("boot.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  uart::init();
  let size = loop {
    println!("READY");

    let received = protocol::receive_kernel_size();

    if is_valid_kernel_size(received) {
      break received as usize;
    }

    println!("ERROR");
  };

  println!("OK");
  loader::load_kernel(size);
  println!("BOOTING");
  uart::flush();
  unsafe { loader::jump_to_kernel() }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
