//! One hardware comparator serves all waits. Rearming replaces the previous deadline. An
//! interrupt request (IRQ) can outlive the alarm that raised it.
//!
//! References
//! - [Arm Generic Timer §3.3, programming the absolute deadline](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf#page=9)
//! - [Wait loop](../sync/wait.rs#L44)

#[cfg(feature = "qemu-virt")]
use crate::drivers::gic::{self, PHYSICAL_TIMER_IRQ};

use crate::{
  arch::aarch64::{cpu::data_sync_barrier, timer},
  sync::critical_section,
};

/// Replaces the current alarm with a new absolute deadline.
pub fn arm(deadline: u64) {
  critical_section::with(|| {
    disarm();
    timer::set_compare_value(deadline);
    timer::enable(true);
  });
}

/// Disarms the comparator and discards pending timer IRQs.
pub fn cancel() {
  critical_section::with(disarm);
}

fn disarm() {
  timer::disable();
  data_sync_barrier();

  #[cfg(feature = "qemu-virt")]
  gic::clear_pending(PHYSICAL_TIMER_IRQ);
}

pub fn handle_interrupt() {
  // A stale timer interrupt can arrive after rearming.
  // Only disarm the comparator if the current alarm has expired.
  if timer::is_expired() {
    disarm();
  }
}
