//! Halt parks the processor with the watchdog disabled. Shutdown requests firmware halt
//! through a watchdog reset.
//!
//! References
//! - [Linux v6.12, Firmware halt sequence](https://github.com/torvalds/linux/blob/v6.12/drivers/watchdog/bcm2835_wdt.c#L153-L178)
//! - [Reset policy](watchdog.rs#L211)

use crate::{
  arch::aarch64::cpu::{self, data_sync_barrier, mask_exceptions},
  drivers::uart,
  platform::watchdog::{self, ResetKind},
};

fn prepare_power_transition() {
  uart::flush();
  mask_exceptions();
}

pub fn reboot() -> ! {
  prepare_power_transition();
  watchdog::force_reset(ResetKind::Reboot);
}

pub fn halt() -> ! {
  prepare_power_transition();

  watchdog::disable();

  data_sync_barrier();
  cpu::halt();
}

pub fn shutdown() -> ! {
  prepare_power_transition();
  watchdog::force_reset(ResetKind::FirmwareHalt);
}
