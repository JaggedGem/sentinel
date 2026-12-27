#[cfg(feature = "qemu-virt")]
use crate::drivers::gic::{self, PHYSICAL_TIMER_IRQ};

use crate::{
  arch::aarch64::{cpu::data_sync_barrier, timer},
  sync::critical_section,
};

/// Replaces the current alarm and clears its completion notification.
pub fn arm(deadline: u64) {
  critical_section::with(|| {
    disarm();
    timer::set_compare_value(deadline);
    timer::enable(true);
  });
}

/// Disarms the comparator and discards pending IRQs. A completed alarm's
/// notification remains available until explicitly reset or rearmed.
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
  // A stale GIC request can arrive after rearming. Only signal completion
  // if the currently enabled comparator has actually reached its deadline.
  if timer::is_expired() {
    disarm();
  }
}
