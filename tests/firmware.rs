//! Compile the firmware modules against host peripherals. Never run boot assembly here.
#![allow(dead_code, unfulfilled_lint_expectations)]

#[path = "../apps/sentinel-os/src"]
mod kernel {
  pub mod byte_size;
  pub mod console;
  pub mod memory;
  pub mod sync;
  pub mod time;
}
use kernel::{memory, sync, time};

#[path = "../apps/sentinel-os/src/arch/aarch64"]
mod aarch64 {
  #[path = "exceptions/context.rs"]
  pub mod context;
  pub mod cpuid;
  pub mod mmu;
  pub use crate::machine::{cpu, exceptions, timer};
}
mod arch {
  pub(crate) use crate::aarch64;
}
use aarch64::cpuid;

#[path = "../apps/sentinel-os/src/drivers"]
mod drivers {
  pub mod bcm2835_irq;
  pub mod bcm2835_pm;
  pub mod bcm2836_irq;
  #[path = "bcm2835_mailbox.rs"]
  pub mod fifo;
  pub mod gic;
  pub mod uart;
  pub use crate::machine::bcm2835_mailbox;
}
#[path = "../apps/sentinel-os/src/firmware/mod.rs"]
mod firmware;
#[path = "../apps/sentinel-os/src/platform/rpi3"]
mod platform {
  pub mod hardware;
  pub mod memory;
  #[path = "watchdog.rs"]
  pub mod pi_watchdog;
  pub mod revision;
  pub use crate::machine::watchdog;
  #[path = "mmio.rs"]
  mod pi_mmio;
  #[path = "../qemu/mmio.rs"]
  mod qemu_mmio;
  pub mod mmio {
    pub use super::pi_mmio::*;
    pub use super::qemu_mmio::{GICC_BASE, GICD_BASE};
  }
  pub const UART_CLOCK_HZ: u32 = 48_000_000;
  const VIDEOCORE_RAM_ALIAS: u32 = 0xc000_0000;
  pub fn init_uart_pins() {}
}
#[path = "../apps/sentinel-os/src/shell"]
mod shell {
  pub mod args;
  pub mod error;
  pub mod hardware;
}

#[path = "../apps/sentinel-chainloader/src/loader.rs"]
mod loader;
#[path = "../apps/sentinel-chainloader/src/protocol.rs"]
mod protocol;
use drivers::uart;

mod machine;
use machine::mmio;

mod test_board;
mod test_console;
mod test_cpuid;
mod test_drivers;
mod test_memory;
mod test_revision;
mod test_ring_buffer;
mod test_time;
