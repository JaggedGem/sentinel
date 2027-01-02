//! Dispatch timer and serial interrupt requests (IRQs) through the Generic Interrupt
//! Controller (GIC). Complete each acknowledged interrupt after servicing its device.
//!
//! References
//! - [Acknowledge and completion](../../drivers/gic.rs#L169)
//! - [QEMU interrupt numbers](https://github.com/qemu/qemu/blob/v9.2.0/hw/arm/virt.c#L159-L221)

use crate::{
  arch::aarch64::exceptions::{self, ExceptionContext},
  drivers::{gic, uart},
  time::alarm,
};

#[unsafe(no_mangle)]
extern "C" fn irq_handler(context: &ExceptionContext) {
  let Some(interrupt) = gic::acknowledge() else {
    return;
  };

  match interrupt.id() {
    gic::PHYSICAL_TIMER_IRQ => alarm::handle_interrupt(),
    gic::UART_IRQ => uart::handle_interrupt(),
    id => {
      let gic::InterruptDiagnostics {
        iar,
        rpr,
        hppir,
        pmr,
        bank,
        enabled,
        pending,
        active,
      } = interrupt.diagnostics();
      let first_id = bank * 32;
      let last_id = first_id + 31;
      let elr = context.elr;
      let spsr = context.spsr;

      panic!(
        "Unexpected GIC interrupt ID {id} on core 0\n\
         ELR_EL1 (return address): {elr:#018X}\n\
         SPSR_EL1 (saved processor state): {spsr:#018X}\n\
         GICC_IAR (acknowledged): {iar:#010X}\n\
         GICC_RPR (running priority): {rpr:#04X}\n\
         GICC_HPPIR (highest-priority pending): {hppir:#010X}\n\
         GICC_PMR (priority mask): {pmr:#04X}\n\
         GICD bank {bank} (IRQs {first_id}-{last_id}) after acknowledge\n\
         Enabled: {enabled:#010X}\n\
         Pending: {pending:#010X}\n\
         Active: {active:#010X}"
      );
    }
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
