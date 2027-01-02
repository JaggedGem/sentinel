//! Bring up the console, exceptions, timer and board before starting the command shell.
//!
//! References
//! - [Assembly entry](arch/aarch64/boot.s#L36)
//! - [Platform selection](platform/mod.rs#L8)

#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod byte_size;
mod console;
mod drivers;
#[cfg(feature = "rpi3")]
mod firmware;
mod memory;
mod platform;
mod shell;
mod sync;
mod time;

use byte_size::ByteSize;
use core::arch::global_asm;
use core::panic::PanicInfo;
use core::ptr as mmio;
use drivers::uart;
use sentinel_layout::PAGE_SIZE;

use crate::arch::aarch64::cache;
use crate::memory::{heap, pmm};
use crate::platform::memory::memory_map;
#[cfg(feature = "rpi3")]
use crate::platform::watchdog;
use crate::{arch::aarch64::mmu, memory::layout::KernelLayout};

use crate::{
  arch::aarch64::{cpu, cpuid, exceptions, timer},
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

  let mem_layout = KernelLayout::from_linker();
  let mem_map = memory_map(
    &mem_layout,
    #[cfg(feature = "rpi3")]
    &clock,
  )
  .expect("Failed to generate a valid memory map");

  let (mem_map, pmm_layout) = pmm::prepare(mem_map);

  unsafe {
    mmu::init(&mem_layout, &mem_map);
    cache::init();
  }

  // SAFETY: prepare returned this map and layout together and reserved the
  // metadata exclusively for the allocator. The MMU identity-mapped it as
  // writable RAM. This is the only initialization, before interrupts are enabled.
  unsafe { pmm::init(&mem_map, pmm_layout) };

  // SAFETY: The PMM is initialized and the MMU identity-mapped usable RAM as writable.
  // Boot code up to this point must run without the global allocator.
  unsafe { heap::init() };

  init_interrupts();

  #[cfg(feature = "rpi3")]
  watchdog::init(&clock);

  print_boot_summary(&clock);

  let mut shell = Shell::new(&clock);
  shell.run();
}

fn print_boot_summary(clock: &Clock) {
  let processor = cpuid::parse_midr(cpu::read_midr());
  let memory = pmm::stats();
  let heap = heap::info();

  println!("SentinelOS {}", env!("CARGO_PKG_VERSION"));
  println!("============================================================");

  println!("\nSystem");
  println!("  Platform              {}", platform::NAME);
  println!(
    "  CPU                   {} (AArch64, EL{})",
    processor.processor_name(),
    cpu::current_el(),
  );
  println!("  Interrupt controller  {}", platform::INTERRUPT_CONTROLLER);
  println!(
    "  Serial console        PL011 at {:#010x}, {} baud",
    platform::mmio::UART_BASE,
    uart::BAUD_RATE,
  );
  println!("  Timer frequency       {} Hz", clock.frequency());

  println!("\nPhysical memory ({} pages)", ByteSize(PAGE_SIZE as u64));
  for (label, frames) in [
    ("Total", memory.total_frames),
    ("Free", memory.unallocated_frames),
    ("Allocated", memory.allocated_frames),
    ("Reserved", memory.reserved_frames),
  ] {
    let size = ByteSize((frames * PAGE_SIZE) as u64);
    println!("  {label:<22}{size} ({frames} frames)");
  }

  println!("\nKernel heap");
  println!("  Capacity              {}", ByteSize(heap.capacity as u64));
  println!("  Physical range        {}", heap.backing);
  println!("\nShell ready. Type 'help' for commands.\n");
}

fn print_memory_fault(fault: &exceptions::MemoryFault) {
  println!();
  println!("Memory abort:");
  println!("  Status: {:?}", fault.status);
  println!("  Access: {:?}", fault.access_type);
  match fault.address {
    Some(address) => println!("  Virtual address: {}", address),
    None => println!("  Virtual address: unavailable"),
  }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  cpu::mask_exceptions();

  println!("\nKERNEL PANIC: {}", info);
  uart::flush();

  cpu::halt()
}
