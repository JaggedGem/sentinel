use crate::{
  arch::aarch64::exceptions::{self, ExceptionContext},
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

pub fn init_interrupts() {
  use crate::{
    arch::aarch64::cpu::data_sync_barrier,
    drivers::gic::{self, PHYSICAL_TIMER_IRQ, UART_IRQ},
    time::alarm,
  };

  gic::init();
  alarm::cancel();
  alarm::reset_notification();

  gic::target_cpu0(UART_IRQ);
  for id in [PHYSICAL_TIMER_IRQ, UART_IRQ] {
    gic::set_priority(id, 0x80);
    gic::set_trigger(id, false);
    gic::enable_interrupt(id);
  }

  uart::enable_rx_interrupts();
  data_sync_barrier();
  // SAFETY: Interrupt sources and vectors are ready, and no critical section is active.
  unsafe { exceptions::enable_irq() };
}
