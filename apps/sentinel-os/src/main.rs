#![no_std]
#![no_main]

mod arch;
mod console;
mod drivers;
#[cfg(feature = "rpi3")]
mod firmware;
#[cfg(feature = "qemu-virt")]
mod interrupts;
mod platform;
mod shell;
mod sync;
mod time;

use core::arch::global_asm;
use core::panic::PanicInfo;
use drivers::uart;

#[cfg(feature = "rpi3")]
use crate::drivers::bcm2835_pm::Watchdog;
use crate::{
  arch::aarch64::{exceptions, timer},
  shell::Shell,
  time::Clock,
};

global_asm!(include_str!("arch/aarch64/boot.s"));

#[cfg(feature = "rpi3")]
const WATCHDOG_TIMEOUT_MILLIS: u32 = 10_000;

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
  exceptions::disable_irq();
  uart::init();

  unsafe {
    exceptions::init();
  }

  let clock = Clock::new();

  // todo: enable the watchdog and handle edge cases
  #[cfg(feature = "rpi3")]
  let mut watchdog = Watchdog::new(WATCHDOG_TIMEOUT_MILLIS).expect("Invalid watchdog timeout");

  timer::disable();

  #[cfg(feature = "qemu-virt")]
  init_interrupts();

  println!("SentinelOS");
  println!("Platform: {}", platform::NAME);
  println!("UART: {:#010x}", platform::UART_BASE);
  println!("Kernel version: {}\n\n", env!("CARGO_PKG_VERSION"));
  println!("Timer frequency: {} Hz", clock.frequency());

  let mut shell = Shell::new(
    &clock,
    #[cfg(feature = "rpi3")]
    &mut watchdog,
  );

  shell.run();
}

#[cfg(feature = "qemu-virt")]
fn init_interrupts() {
  use crate::{
    arch::aarch64::cpu::data_sync_barrier,
    drivers::gic::{self, PHYSICAL_TIMER_IRQ, UART_IRQ},
    time::alarm,
  };

  gic::init();
  alarm::cancel();
  alarm::reset_notification();

  gic::target_cpu0(UART_IRQ);
  for id in [PHYSICAL_TIMER_IRQ, UART_IRQ] {
    gic::set_priority(id, 0x80);
    gic::set_trigger(id, false);
    gic::enable_interrupt(id);
  }

  uart::enable_rx_interrupts();
  data_sync_barrier();
  // SAFETY: Interrupt sources and vectors are ready, and no critical section is active.
  unsafe { exceptions::enable_irq() };
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
  println!("\nKERNEL PANIC: {}", info);

  loop {
    core::hint::spin_loop();
  }
}
