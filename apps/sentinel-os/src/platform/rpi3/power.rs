use crate::{
  arch::aarch64::cpu::{self, data_sync_barrier, mask_exceptions},
  drivers::{bcm2835_pm::Watchdog, uart},
};

const RESET_TIMEOUT_MILLIS: u32 = 1;

fn prepare_power_transition() {
  uart::flush();
  mask_exceptions();
}

fn trigger_reset(wdog: &mut Watchdog) -> ! {
  wdog
    .set_timeout(RESET_TIMEOUT_MILLIS)
    .expect("Invalid reset timeout");

  wdog.enable();

  data_sync_barrier();
  cpu::halt();
}

pub fn reboot(wdog: &mut Watchdog) -> ! {
  prepare_power_transition();
  trigger_reset(wdog);
}

pub fn halt(wdog: &Watchdog) -> ! {
  prepare_power_transition();

  wdog.disable();

  data_sync_barrier();
  cpu::halt();
}

pub fn shutdown(wdog: &mut Watchdog) -> ! {
  prepare_power_transition();

  wdog.request_firmware_halt();
  data_sync_barrier();

  trigger_reset(wdog);
}
