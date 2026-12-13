#![no_std]
#![no_main]

use core::{arch::global_asm, panic::PanicInfo};

global_asm!(include_str!("arch/aarch64/boot.s"));

#[unsafe(no_mangle)]
extern "C" fn kernel_main() -> ! {
  loop {
    core::hint::spin_loop();
  }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
  loop {
    core::hint::spin_loop();
  }
}
