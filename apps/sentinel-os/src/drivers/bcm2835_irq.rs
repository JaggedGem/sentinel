use core::ptr::{read_volatile, write_volatile};

use crate::arch::aarch64::cpu::data_sync_barrier;

const IRQ_BASE: usize = 0x3F00_B000;

const IRQ_BASIC_PENDING: usize = IRQ_BASE + 0x200; // Basic interrupt status
const IRQ_PENDING_1: usize = IRQ_BASE + 0x204; // Pending interrupts 0–31
const IRQ_PENDING_2: usize = IRQ_BASE + 0x208; // Pending interrupts 32–63
const FIQ_CONTROL: usize = IRQ_BASE + 0x20C; // FIQ selection and enable
const ENABLE_IRQS_1: usize = IRQ_BASE + 0x210; // Enable interrupts 0–31
const ENABLE_IRQS_2: usize = IRQ_BASE + 0x214; // Enable interrupts 32–63
const ENABLE_BASIC_IRQS: usize = IRQ_BASE + 0x218; // Enable basic interrupts
const DISABLE_IRQS_1: usize = IRQ_BASE + 0x21C; // Disable interrupts 0–31
const DISABLE_IRQS_2: usize = IRQ_BASE + 0x220; // Disable interrupts 32–63
const DISABLE_BASIC_IRQS: usize = IRQ_BASE + 0x224; // Disable basic interrupts

pub fn init() {
  // disable all peripheral interrupts
  unsafe {
    write_volatile(DISABLE_BASIC_IRQS as *mut u32, 0xFF);
    write_volatile(DISABLE_IRQS_1 as *mut u32, u32::MAX);
    write_volatile(DISABLE_IRQS_2 as *mut u32, u32::MAX);
  }

  // disable FIQ forwarding
  unsafe {
    write_volatile(FIQ_CONTROL as *mut u32, 0);
  }

  data_sync_barrier();
}

fn peripheral_irq_bit(id: u32, bank_1: usize, bank_2: usize) -> (usize, u32) {
  match id {
    0..=31 => (bank_1, 1 << id),
    32..=63 => (bank_2, 1 << (id - 32)),
    _ => panic!("Invalid peripheral interrupt id ({}) provided", id),
  }
}

/// Enables a peripheral interrupt. IDs outside `0..=63` panic.
pub fn enable_interrupt(id: u32) {
  let (register, mask) = peripheral_irq_bit(id, ENABLE_IRQS_1, ENABLE_IRQS_2);

  unsafe {
    write_volatile(register as *mut u32, mask);
  }

  data_sync_barrier();
}

/// Disables a peripheral interrupt. IDs outside `0..=63` panic.
pub fn disable_interrupt(id: u32) {
  let (register, mask) = peripheral_irq_bit(id, DISABLE_IRQS_1, DISABLE_IRQS_2);

  unsafe {
    write_volatile(register as *mut u32, mask);
  }

  data_sync_barrier();
}

/// Checks whether a peripheral interrupt is pending. IDs outside `0..=63` panic.
pub fn is_pending(id: u32) -> bool {
  let (register, mask) = peripheral_irq_bit(id, IRQ_PENDING_1, IRQ_PENDING_2);

  let pending = unsafe { read_volatile(register as *const u32) };

  pending & mask != 0
}
