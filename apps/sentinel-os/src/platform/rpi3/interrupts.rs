//! Service the physical timer interrupt and the peripheral controller behind the graphics
//! processor (GPU) interrupt line. The serial interrupt is in the second peripheral bank.
//!
//! References
//! - [Local controller routing](https://datasheets.raspberrypi.com/bcm2836/bcm2836-peripherals.pdf#page=4)
//! - [Peripheral interrupt banks](https://datasheets.raspberrypi.com/bcm2835/bcm2835-peripherals.pdf#page=109)

use sentinel_bitops::BitOps;

use crate::{
  arch::aarch64::{cpu::data_sync_barrier, exceptions},
  drivers::{bcm2835_irq, bcm2836_irq, uart},
  exceptions::ExceptionContext,
  time::alarm,
};

const EXPECTED_LOCAL_IRQ_SOURCES: u32 =
  bcm2836_irq::CNTPNSIRQ_MASK | bcm2836_irq::GPU_IRQ_SOURCE_MASK;

const UART_IRQ: u32 = 57;
const UART_IRQ_MASK: u32 =
  sentinel_bitops::bit_mask!(u32, UART_IRQ - bcm2835_irq::BANK_2_FIRST_IRQ);
const EXPECTED_BANK_1_IRQS: u32 = 0;
const EXPECTED_BANK_2_IRQS: u32 = UART_IRQ_MASK;
const EXPECTED_BASIC_IRQS: u32 = 0;

#[unsafe(no_mangle)]
extern "C" fn irq_handler(_context: &ExceptionContext) {
  let sources = bcm2836_irq::pending_sources();

  let unexpected_sources = sources.get_mask(!EXPECTED_LOCAL_IRQ_SOURCES);
  if unexpected_sources != 0 {
    let basic_pending = bcm2835_irq::basic_pending();
    let pending_bank_1 = bcm2835_irq::pending_bank_1();
    let pending_bank_2 = bcm2835_irq::pending_bank_2();

    panic!(
      "Unexpected local IRQ on core 0\n\
       BCM2836 local sources: {sources:#010X}\n\
       Unexpected local bits: {unexpected_sources:#010X}\n\
       BCM2835 basic pending: {basic_pending:#010X}\n\
       BCM2835 pending bank 1 (IRQs 0-31): {pending_bank_1:#010X}\n\
       BCM2835 pending bank 2 (IRQs 32-63): {pending_bank_2:#010X}"
    );
  }

  if bcm2836_irq::physical_timer_pending(sources) {
    alarm::handle_interrupt();
  }

  if bcm2836_irq::gpu_irq_pending(sources) {
    let basic_pending = bcm2835_irq::basic_pending();
    let pending_bank_1 = bcm2835_irq::pending_bank_1();
    let pending_bank_2 = bcm2835_irq::pending_bank_2();

    let unexpected_bank_1 = pending_bank_1.get_mask(!EXPECTED_BANK_1_IRQS);
    let unexpected_bank_2 = pending_bank_2.get_mask(!EXPECTED_BANK_2_IRQS);
    let unexpected_basic =
      basic_pending.get_mask(bcm2835_irq::BASIC_IRQ_MASK & !EXPECTED_BASIC_IRQS);

    if pending_bank_2.has_any(UART_IRQ_MASK) {
      uart::handle_interrupt();
      data_sync_barrier();
    }

    if unexpected_bank_1 != 0 || unexpected_bank_2 != 0 || unexpected_basic != 0 {
      panic!(
        "Unexpected peripheral IRQ on core 0\n\
         BCM2836 local sources: {sources:#010X}\n\
         BCM2835 basic pending: {basic_pending:#010X} (unexpected: {unexpected_basic:#010X})\n\
         BCM2835 pending bank 1 (IRQs 0-31): {pending_bank_1:#010X} (unexpected: {unexpected_bank_1:#010X})\n\
         BCM2835 pending bank 2 (IRQs 32-63): {pending_bank_2:#010X} (unexpected: {unexpected_bank_2:#010X})"
      );
    }
  }
}

pub fn init_interrupts() {
  bcm2835_irq::init();
  bcm2836_irq::init();
  bcm2836_irq::route_gpu_irq_to_core0();

  alarm::cancel();

  bcm2836_irq::enable_physical_timer_irq();

  bcm2835_irq::enable_interrupt(UART_IRQ);
  uart::enable_rx_interrupts();

  data_sync_barrier();

  unsafe {
    exceptions::enable_irq();
  }
}
