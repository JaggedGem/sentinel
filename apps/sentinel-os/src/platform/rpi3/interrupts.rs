use crate::{
  arch::aarch64::{cpu::data_sync_barrier, exceptions},
  drivers::bcm2836_irq,
  exceptions::ExceptionContext,
  time::alarm,
};

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  if bcm2836_irq::physical_timer_pending() {
    alarm::handle_interrupt();
  }
}

pub fn init_interrupts() {
  alarm::cancel();
  alarm::reset_notification();
  bcm2836_irq::enable_physical_timer_irq();
  data_sync_barrier();
  unsafe {
    exceptions::enable_irq();
  }
}
