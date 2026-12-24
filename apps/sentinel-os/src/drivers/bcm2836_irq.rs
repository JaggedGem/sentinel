use core::ptr::{read_volatile, write_volatile};

const LOCAL_BASE: usize = 0x40000000;
const CORE0_TIMER_IRQ_CONTROL: usize = LOCAL_BASE + 0x40;
const CORE0_IRQ_SOURCE: usize = LOCAL_BASE + 0x60;
const CNTPNSIRQ_MASK: u32 = 1 << 1; // the bit at index 1 corresponds to the Non-secure Physical Timer
const CNTPNSFIQ_MASK: u32 = 1 << 5;

pub fn pending_sources() -> u32 {
  unsafe { read_volatile(CORE0_IRQ_SOURCE as *const u32) }
}

pub fn physical_timer_pending() -> bool {
  pending_sources() & CNTPNSIRQ_MASK != 0
}

pub fn enable_physical_timer_irq() {
  unsafe {
    let prev = read_volatile(CORE0_TIMER_IRQ_CONTROL as *const u32);
    let prev = prev & !(1 << 5); // clear bit 5 (required for the enable to work)
    write_volatile(CORE0_TIMER_IRQ_CONTROL as *mut u32, prev | CNTPNSIRQ_MASK); // set bit 1 to 1
  }
}
