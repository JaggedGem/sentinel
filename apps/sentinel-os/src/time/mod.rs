#[cfg(feature = "qemu-virt")]
pub mod alarm;

use core::hint::spin_loop;
use core::time::Duration;

use crate::arch::aarch64::timer;
#[cfg(feature = "qemu-virt")]
use crate::sync::wait::{assert_can_wait, wait_for};

const NANOS_PER_SECOND: u128 = 1_000_000_000;

pub struct Clock {
  frequency: u64,
  boot_counter: u64,
}

impl Clock {
  pub fn new() -> Self {
    let frequency = timer::frequency();

    assert!(frequency != 0, "Invalid timer frequency");

    Self {
      frequency,
      boot_counter: timer::counter(),
    }
  }

  pub fn frequency(&self) -> u64 {
    self.frequency
  }

  pub fn uptime(&self) -> Duration {
    let elapsed = timer::counter().wrapping_sub(self.boot_counter);

    self.ticks_to_duration(elapsed)
  }

  pub fn ticks_to_duration(&self, ticks: u64) -> Duration {
    let seconds = ticks / self.frequency;
    let remainder = ticks % self.frequency;

    let nanos = remainder as u128 * NANOS_PER_SECOND / self.frequency as u128;

    Duration::new(seconds, nanos as u32)
  }

  pub fn duration_to_ticks(&self, duration: Duration) -> u64 {
    let ticks = duration
      .as_nanos()
      .checked_mul(u128::from(self.frequency))
      .expect("Duration too large")
      .div_ceil(NANOS_PER_SECOND);

    u64::try_from(ticks).expect("Duration too large")
  }

  #[cfg_attr(
    feature = "qemu-virt",
    allow(dead_code, reason = "available for hardware delays")
  )]
  pub fn delay(&self, duration: Duration) {
    let start = timer::counter();
    let ticks = self.duration_to_ticks(duration);

    while timer::counter().wrapping_sub(start) < ticks {
      spin_loop();
    }
  }

  pub fn sleep(&self, duration: Duration) {
    if duration.is_zero() {
      return;
    }

    #[cfg(feature = "qemu-virt")]
    {
      assert_can_wait();
      alarm::arm(self.deadline_after(duration));
      wait_for(|| alarm::has_fired().then_some(()));
    }

    #[cfg(feature = "rpi3")]
    self.delay(duration);
  }

  #[cfg(feature = "qemu-virt")]
  pub fn deadline_after(&self, duration: Duration) -> u64 {
    timer::counter()
      .checked_add(self.duration_to_ticks(duration))
      .expect("Timer deadline overflow")
  }
}
