//! Use the Power State Coordination Interface (PSCI) for machine reset and power-off.
//!
//! References
//! - [Arm PSCI 1.3 §5.10, system shutdown](https://documentation-service.arm.com/static/6703a8b8d7e4b739d817e10d#page=61)
//! - [Arm PSCI 1.3 §5.12, cold reset](https://documentation-service.arm.com/static/6703a8b8d7e4b739d817e10d#page=63)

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
