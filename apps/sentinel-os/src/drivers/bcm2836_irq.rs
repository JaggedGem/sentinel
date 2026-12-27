use core::ptr::{read_volatile, write_volatile};

use crate::arch::aarch64::cpu::data_sync_barrier;

const LOCAL_BASE: usize = 0x40000000;
const CORE0_TIMER_IRQ_CONTROL: usize = LOCAL_BASE + 0x40;
const CORE0_IRQ_SOURCE: usize = LOCAL_BASE + 0x60;
const CNTPNSIRQ_MASK: u32 = 1 << 1; // the bit at index 1 corresponds to the IRQ Non-secure Physical Timer
const CNTPNSFIQ_MASK: u32 = 1 << 5; // the bit at index 5 corresponds to the FIQ Non-secure Physical Timer

const GPU_IRQ_ROUTING: usize = LOCAL_BASE + 0x0C;
const GPU_IRQ_ROUTING_MASK: u32 = 0b11;
const GPU_IRQ_SOURCE_MASK: u32 = 1 << 8;

pub fn pending_sources() -> u32 {
  unsafe { read_volatile(CORE0_IRQ_SOURCE as *const u32) }
}

pub fn physical_timer_pending() -> bool {
  pending_sources() & CNTPNSIRQ_MASK != 0
}

pub fn enable_physical_timer_irq() {
  unsafe {
    let prev = read_volatile(CORE0_TIMER_IRQ_CONTROL as *const u32);
    let prev = prev & !CNTPNSFIQ_MASK; // clear bit 5 (required for the enable to work)
    write_volatile(CORE0_TIMER_IRQ_CONTROL as *mut u32, prev | CNTPNSIRQ_MASK); // set bit 1 to 1

    data_sync_barrier();
  }
}

pub fn route_gpu_irq_to_core0() {
  unsafe {
    let cur = read_volatile(GPU_IRQ_ROUTING as *const u32);
    write_volatile(GPU_IRQ_ROUTING as *mut u32, cur & !GPU_IRQ_ROUTING_MASK); // clear bits 0-1 to mark the destination as core 0
  }

  data_sync_barrier();
}

pub fn gpu_irq_pending() -> bool {
  let source = pending_sources();
  source & GPU_IRQ_SOURCE_MASK != 0
}
