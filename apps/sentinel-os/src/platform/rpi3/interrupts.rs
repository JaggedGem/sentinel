use core::sync::atomic::{AtomicBool, Ordering};

use crate::{arch::aarch64::timer, drivers::bcm2836_irq, exceptions::ExceptionContext};

static TIMER_FIRED: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  if bcm2836_irq::physical_timer_pending() {
    timer::disable();
    TIMER_FIRED.store(true, Ordering::Relaxed);
  }
}
