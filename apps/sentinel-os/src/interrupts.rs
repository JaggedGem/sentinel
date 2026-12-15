use crate::{
  arch::aarch64::exceptions::ExceptionContext,
  drivers::{gic, uart},
  time::alarm,
};

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  let Some(interrupt) = gic::acknowledge() else {
    return;
  };

  match interrupt.id() {
    gic::PHYSICAL_TIMER_IRQ => alarm::handle_interrupt(),
    gic::UART_IRQ => uart::handle_interrupt(),
    id => gic::mask_unexpected(id),
  }

  gic::complete(interrupt);
}
