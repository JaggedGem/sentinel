//! Accept a length, acknowledge it, receive the kernel and transfer control.
//!
//! References
//! - [Assembly entry](boot.s#L33)
//! - [Host handshake](../../../tools/sentinel-deploy/src/protocol.rs#L30)

#![no_std]
#![no_main]

mod loader;
mod platform;
mod protocol;
mod uart;

use core::arch::global_asm;
use core::panic::PanicInfo;

use crate::loader::is_valid_kernel_size;

global_asm!(
  include_str!("boot.s"),
  spsr_daif = const sentinel_bitops::field_mask!(u64, 6, 4),
  hcr_rw = const sentinel_bitops::bit_mask!(u64, 31),
  scr_ns = const sentinel_bitops::bit_mask!(u64, 0),
  scr_hce = const sentinel_bitops::bit_mask!(u64, 8),
  scr_rw = const sentinel_bitops::bit_mask!(u64, 10),
  scr_res1 = const sentinel_bitops::field_mask!(u64, 4, 2),
  mpidr_aff0_to_aff2 = const sentinel_bitops::field_mask!(u64, 0, 24),
  mpidr_aff3 = const sentinel_bitops::field_mask!(u64, 32, 8),
);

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
  println!("\nCHAINLOADER PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
