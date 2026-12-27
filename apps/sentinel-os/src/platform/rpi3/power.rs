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
