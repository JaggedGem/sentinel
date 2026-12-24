use core::{
  hint::spin_loop,
  sync::atomic::{AtomicBool, Ordering},
};

use crate::{
  arch::aarch64::{exceptions, timer},
  drivers::bcm2836_irq,
  exceptions::ExceptionContext,
  println,
};

static TIMER_FIRED: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  if bcm2836_irq::physical_timer_pending() {
    timer::disable();
    TIMER_FIRED.store(true, Ordering::Relaxed);
  }
}

pub fn test_timer_irq() {
  println!("Awaiting timer for 1 second...");
  let cycles = timer::counter();
  let frequency = timer::frequency();
  timer::set_compare_value(cycles + frequency); // set deadline for 1 second of cycles from now
  timer::enable(true);
  bcm2836_irq::enable_physical_timer_irq();
  unsafe {
    exceptions::enable_irq();
  }

  while !TIMER_FIRED.load(Ordering::Relaxed) {
    spin_loop();
  }

  println!("Timer fired after {} cycles", frequency)
}
