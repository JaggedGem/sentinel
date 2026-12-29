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

use crate::platform::memory::ram_region;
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
  {
    use crate::platform::memory::vc_ram_region;

    let region = match vc_ram_region(&clock) {
      Ok(val) => val,
      Err(error) => panic!("Failed to get a valid region of ram\nError: {:?}", error),
    };

    println!("\nPhysical VideoCore RAM:");
    println!("Start: {}", region.start());
    println!("End: {} (exclusive)", region.end());
    println!(
      "Size: {} MiB ({} bytes)\n",
      region.size() / 1024 / 1024,
      region.size()
    );
  }

  #[cfg(feature = "rpi3")]
  let region = match ram_region(&clock) {
    Ok(val) => val,
    Err(error) => panic!("Failed to get a valid region of ram\nError: {:?}", error),
  };
  #[cfg(feature = "qemu-virt")]
  {
    use crate::{memory::layout::KernelLayout, platform::memory::memory_map};

    let mem_layout = KernelLayout::from_linker();
    let mem_map = memory_map(&mem_layout).expect("Failed to generate a valid memory map");

    println!("Constructed memory map:");
    println!("Total memory: {}", mem_map.total_size() / 1024 / 1024);
    println!("Usable memory: {}", mem_map.usable_size() / 1024 / 1024);
    println!("Reserved memory: {}", mem_map.unavailable_size());
  }

  #[cfg(feature = "qemu-virt")]
  let region = ram_region();

  println!("Physical RAM:");
  println!("Start: {}", region.start());
  println!("End: {} (exclusive)", region.end());
  println!(
    "Size: {} MiB ({} bytes)",
    region.size() / 1024 / 1024,
    region.size()
  );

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
