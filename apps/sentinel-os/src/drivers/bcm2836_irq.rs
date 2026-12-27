use core::ptr::{read_volatile, write_volatile};

use crate::arch::aarch64::cpu::data_sync_barrier;

const LOCAL_BASE: usize = 0x40000000;
const CORE0_TIMER_CONTROL: usize = LOCAL_BASE + 0x40;
const CORE0_IRQ_SOURCE: usize = LOCAL_BASE + 0x60;
pub(crate) const CNTPNSIRQ_MASK: u32 = 1 << 1; // the bit at index 1 corresponds to the IRQ Non-secure Physical Timer
const CNTPNSFIQ_MASK: u32 = 1 << 5; // the bit at index 5 corresponds to the FIQ Non-secure Physical Timer

const GPU_IRQ_ROUTING: usize = LOCAL_BASE + 0x0C;
const GPU_IRQ_ROUTING_MASK: u32 = 0b11;
pub(crate) const GPU_IRQ_SOURCE_MASK: u32 = 1 << 8;

const PMU_ROUTING_CLEAR: usize = LOCAL_BASE + 0x14;
const CORE0_PMU_ROUTING_MASK: u32 = (1 << 4) | (1 << 0);

const CORE0_MAILBOX_INTERRUPT_CONTROL: usize = LOCAL_BASE + 0x50;
const CORE0_MAILBOX_CLEAR_BASE: usize = LOCAL_BASE + 0xC0;

const AXI_OUTSTANDING_CONTROL: usize = LOCAL_BASE + 0x30;

const LOCAL_TIMER_CONTROL: usize = LOCAL_BASE + 0x34;
const LOCAL_TIMER_CONTROL_MASK: u32 = (1 << 29) | (1 << 28);

pub fn init() {
  unsafe {
    write_volatile(PMU_ROUTING_CLEAR as *mut u32, CORE0_PMU_ROUTING_MASK); // disable PMU routing by writing to the write-clear register
    write_volatile(CORE0_TIMER_CONTROL as *mut u32, 0x00);
    write_volatile(CORE0_MAILBOX_INTERRUPT_CONTROL as *mut u32, 0x00);

    // clear all 4 mailboxes for core 0 by writing to their respective write-clear registers
    // each register is a 32-bit one so it occupies 4 bytes
    for i in 0..4 {
      write_volatile((CORE0_MAILBOX_CLEAR_BASE + i * 4) as *mut u32, u32::MAX);
    }

    write_volatile(AXI_OUTSTANDING_CONTROL as *mut u32, 0x00);

    let cur = read_volatile(LOCAL_TIMER_CONTROL as *const u32);
    write_volatile(
      LOCAL_TIMER_CONTROL as *mut u32,
      cur & !LOCAL_TIMER_CONTROL_MASK,
    );
  }

  data_sync_barrier();
}

pub fn pending_sources() -> u32 {
  unsafe { read_volatile(CORE0_IRQ_SOURCE as *const u32) }
}

pub fn physical_timer_pending(sources: u32) -> bool {
  sources & CNTPNSIRQ_MASK != 0
}

pub fn enable_physical_timer_irq() {
  unsafe {
    let prev = read_volatile(CORE0_TIMER_CONTROL as *const u32);
    let prev = prev & !CNTPNSFIQ_MASK; // clear bit 5 (required for the enable to work)
    write_volatile(CORE0_TIMER_CONTROL as *mut u32, prev | CNTPNSIRQ_MASK); // set bit 1 to 1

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

pub fn gpu_irq_pending(sources: u32) -> bool {
  sources & GPU_IRQ_SOURCE_MASK != 0
}
