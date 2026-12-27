use crate::{
  arch::aarch64::{cpu::data_sync_barrier, exceptions},
  drivers::{bcm2835_irq, bcm2836_irq, uart},
  exceptions::ExceptionContext,
  time::alarm,
};

const UART_IRQ: u32 = 57;

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  if bcm2836_irq::physical_timer_pending() {
    alarm::handle_interrupt();
  }

  if bcm2836_irq::gpu_irq_pending() && bcm2835_irq::is_pending(UART_IRQ) {
    uart::handle_interrupt();
    data_sync_barrier();
  }
}

pub fn init_interrupts() {
  bcm2835_irq::init();
  bcm2836_irq::route_gpu_irq_to_core0();

  alarm::cancel();
  alarm::reset_notification();

  bcm2836_irq::enable_physical_timer_irq();

  bcm2835_irq::enable_interrupt(UART_IRQ);
  uart::enable_rx_interrupts();

  data_sync_barrier();

  unsafe {
    exceptions::enable_irq();
  }
}
