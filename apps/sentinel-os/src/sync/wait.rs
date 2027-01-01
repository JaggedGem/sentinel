//! Sleep until a condition succeeds, a deadline expires or the watchdog needs service. Wait
//! for interrupt (WFI) can wake for unrelated interrupts, so every wakeup rechecks the
//! condition.
//!
//! References
//! - [Alarm replacement](../time/alarm.rs#L17)
//! - [Watchdog feed schedule](../platform/rpi3/watchdog.rs#L91)

use core::cmp::min;

use crate::{
  arch::aarch64::{cpu::wait_for_interrupt, exceptions::irq_is_masked, timer},
  platform::watchdog,
  sync::critical_section,
  time::alarm,
};

enum WaitStep<T> {
  Ready(T),
  TimedOut,
  Retry,
}

pub fn assert_can_wait() {
  assert!(
    !irq_is_masked(),
    "Interrupt-driven waiting requires IRQs enabled"
  );
}

fn earliest_deadline(user_deadline: Option<u64>) -> Option<u64> {
  match (user_deadline, watchdog::next_feed_deadline()) {
    (None, None) => None,
    (None, Some(val)) | (Some(val), None) => Some(val),
    (Some(user_val), Some(val)) => Some(min(user_val, val)),
  }
}

/// Waits in normal kernel execution with IRQs enabled on entry.
/// This function is watchdog timeout aware.
///
/// The condition runs with IRQs masked and must be short and non-blocking.
/// Calling this from an IRQ handler or an IRQ-masked critical section panics.
fn wait_internal<T>(deadline: Option<u64>, mut condition: impl FnMut() -> Option<T>) -> Option<T> {
  assert_can_wait();

  loop {
    watchdog::service();

    let step = critical_section::with(|| {
      if let Some(val) = condition() {
        return WaitStep::Ready(val);
      }

      if deadline.is_some_and(|deadline| timer::counter() >= deadline) {
        return WaitStep::TimedOut;
      }

      match earliest_deadline(deadline) {
        Some(d) if timer::counter() >= d => {
          return WaitStep::Retry;
        }
        Some(d) => alarm::arm(d),
        None => alarm::cancel(),
      }

      // An IRQ arriving after the check stays pending and wakes WFI
      // even with PSTATE.I set. Restoring the mask lets its handler run.
      wait_for_interrupt();

      WaitStep::Retry
    });

    match step {
      WaitStep::Ready(value) => {
        alarm::cancel();
        return Some(value);
      }
      WaitStep::TimedOut => {
        alarm::cancel();
        return None;
      }
      WaitStep::Retry => continue,
    }
  }
}

pub fn wait_for<T>(condition: impl FnMut() -> Option<T>) -> T {
  wait_internal(None, condition).unwrap()
}

/// Waits until the condition succeeds or the absolute deadline expires.
///
/// If both occur, the condition takes priority.
/// Returns None if the deadline expires before the condition succeeds.
pub fn wait_for_until<T>(deadline: u64, condition: impl FnMut() -> Option<T>) -> Option<T> {
  wait_internal(Some(deadline), condition)
}
