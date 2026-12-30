//! Bring up the console, exceptions, timer and board before starting the command shell.
//!
//! References
//! - [Assembly entry](arch/aarch64/boot.s#L36)
//! - [Platform selection](platform/mod.rs#L8)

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
use core::fmt;
use core::panic::PanicInfo;
use drivers::uart;

use crate::platform::memory::memory_map;
#[cfg(feature = "rpi3")]
use crate::platform::watchdog;
use crate::{arch::aarch64::mmu, memory::layout::KernelLayout};

use crate::{
  arch::aarch64::{cpu, exceptions, timer},
  platform::interrupts::init_interrupts,
  shell::Shell,
  time::Clock,
};

global_asm!(
  include_str!("arch/aarch64/boot.s"),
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
  exceptions::disable_irq();
  uart::init();

  unsafe {
    exceptions::init();
  }

  let clock = Clock::new();

  timer::disable();

  unsafe {
    mmu::init();
  }

  init_interrupts();

  #[cfg(feature = "rpi3")]
  watchdog::init(&clock);

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}", env!("CARGO_PKG_VERSION"));
  println!("Timer frequency: {} Hz", clock.frequency());

  let mem_layout = KernelLayout::from_linker();
  let mem_map = memory_map(
    &mem_layout,
    #[cfg(feature = "rpi3")]
    &clock,
  )
  .expect("Failed to generate a valid memory map");

  println!("\nMemory map:");
  println!("Total memory: {}", ByteSize(mem_map.total_size()));
  println!("Usable memory: {}", ByteSize(mem_map.usable_size()));
  println!(
    "Reserved memory: {}\n",
    ByteSize(mem_map.unavailable_size())
  );

  let mut shell = Shell::new(&clock);

  shell.run();
}

struct ByteSize(u64);

impl fmt::Display for ByteSize {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];

    let unit_index = self.0.checked_ilog2().unwrap_or(0) / 10;
    let unit = UNITS[unit_index as usize];
    let divisor = 1_u64 << (unit_index * 10);
    let whole = self.0 / divisor;
    let hundredths = u128::from(self.0 % divisor) * 100 / u128::from(divisor);

    if hundredths == 0 {
      write!(f, "{whole} {unit}")
    } else {
      write!(f, "{whole}.{hundredths:02} {unit}")
    }
  }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  cpu::mask_exceptions();

  println!("\nKERNEL PANIC: {}", info);
  uart::flush();

  cpu::halt()
}
