use crate::{
  arch::aarch64::cpu::{self, data_sync_barrier, mask_exceptions},
  drivers::{psci, uart},
};

fn prepare_power_transition() {
  uart::flush();
  mask_exceptions();
  data_sync_barrier();
}

pub fn reboot() -> ! {
  prepare_power_transition();

  psci::system_reset()
}

pub fn shutdown() -> ! {
  prepare_power_transition();

  psci::system_off()
}

pub fn halt() -> ! {
  uart::flush();
  data_sync_barrier();

  cpu::halt()
}
