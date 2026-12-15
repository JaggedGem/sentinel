use crate::{
  arch::aarch64::{cpu::wait_for_interrupt, exceptions::irq_is_masked},
  sync::critical_section,
};

pub fn assert_can_wait() {
  assert!(
    !irq_is_masked(),
    "Interrupt-driven waiting requires IRQs enabled"
  );
}

/// Waits in normal kernel execution with IRQs enabled on entry.
///
/// The condition runs with IRQs masked and must be short and non-blocking.
/// Calling this from an IRQ handler or an IRQ-masked critical section panics.
pub fn wait_for<T>(mut condition: impl FnMut() -> Option<T>) -> T {
  assert_can_wait();

  loop {
    if let Some(value) = critical_section::with(|| {
      let result = condition();
      if result.is_none() {
        // An IRQ arriving after the check stays pending and wakes WFI
        // even with PSTATE.I set. Restoring the mask lets its handler run.
        wait_for_interrupt();
      }
      result
    }) {
      return value;
    }
  }
}
