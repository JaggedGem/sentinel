use crate::{
  arch::aarch64::cpu::{self, mask_exceptions},
  drivers::{psci, uart},
};

fn prepare_power_transition() {
  uart::flush();
  mask_exceptions();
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
  prepare_power_transition();

  cpu::halt()
}
