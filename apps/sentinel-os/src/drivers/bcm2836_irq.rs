//! Route local and graphics processor (GPU) interrupts to core 0. The performance
//! monitoring unit (PMU) and local timer have independent controls.
//!
//! References
//! - [BCM2836 §3.2, interrupt routing](https://datasheets.raspberrypi.com/bcm2836/bcm2836-peripherals.pdf#page=4)
//! - [BCM2836 §§4.4–4.11, control and source registers](https://datasheets.raspberrypi.com/bcm2836/bcm2836-peripherals.pdf#page=11)

use sentinel_bitops::{BitField, BitOps, bit_mask};

use crate::mmio::{read_volatile, write_volatile};

use crate::arch::aarch64::cpu::data_sync_barrier;

const LOCAL_TIMER_ENABLE_AND_IRQ: BitField = BitField::new(28, 2);
const GPU_IRQ_TARGET_CORE: BitField = BitField::new(0, 2);

const LOCAL_BASE: usize = 0x40000000;
const CORE0_TIMER_CONTROL: usize = LOCAL_BASE + 0x40;
const CORE0_IRQ_SOURCE: usize = LOCAL_BASE + 0x60;
// CNTPNS is the non-secure physical timer. IRQ and FIQ select normal and
// fast interrupt delivery respectively.
pub(crate) const CNTPNSIRQ_MASK: u32 = bit_mask!(u32, 1); // the bit at index 1 corresponds to the IRQ Non-secure Physical Timer
const CNTPNSFIQ_MASK: u32 = bit_mask!(u32, 5); // the bit at index 5 corresponds to the FIQ Non-secure Physical Timer

const GPU_IRQ_ROUTING: usize = LOCAL_BASE + 0x0C;
pub(crate) const GPU_IRQ_SOURCE_MASK: u32 = bit_mask!(u32, 8);

const PMU_ROUTING_CLEAR: usize = LOCAL_BASE + 0x14;
const CORE0_PMU_ROUTING_MASK: u32 = bit_mask!(u32, 4) | bit_mask!(u32, 0);

const CORE0_MAILBOX_INTERRUPT_CONTROL: usize = LOCAL_BASE + 0x50;
const CORE0_MAILBOX_CLEAR_BASE: usize = LOCAL_BASE + 0xC0;

const AXI_OUTSTANDING_CONTROL: usize = LOCAL_BASE + 0x30;

const LOCAL_TIMER_CONTROL: usize = LOCAL_BASE + 0x34;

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

    let mut control = read_volatile(LOCAL_TIMER_CONTROL as *const u32);
    control
      .clear_field::<{ LOCAL_TIMER_ENABLE_AND_IRQ.offset }, { LOCAL_TIMER_ENABLE_AND_IRQ.width }>();
    write_volatile(LOCAL_TIMER_CONTROL as *mut u32, control);
  }

  data_sync_barrier();
}

pub fn pending_sources() -> u32 {
  unsafe { read_volatile(CORE0_IRQ_SOURCE as *const u32) }
}

pub fn physical_timer_pending(sources: u32) -> bool {
  sources.has_any(CNTPNSIRQ_MASK)
}

pub fn enable_physical_timer_irq() {
  unsafe {
    let mut control = read_volatile(CORE0_TIMER_CONTROL as *const u32);
    control.clear_mask(CNTPNSFIQ_MASK);
    control.set_mask(CNTPNSIRQ_MASK);
    write_volatile(CORE0_TIMER_CONTROL as *mut u32, control);

    data_sync_barrier();
  }
}

pub fn route_gpu_irq_to_core0() {
  unsafe {
    let mut routing = read_volatile(GPU_IRQ_ROUTING as *const u32);
    routing.clear_field::<{ GPU_IRQ_TARGET_CORE.offset }, { GPU_IRQ_TARGET_CORE.width }>();
    write_volatile(GPU_IRQ_ROUTING as *mut u32, routing);
  }

  data_sync_barrier();
}

pub fn gpu_irq_pending(sources: u32) -> bool {
  sources.has_any(GPU_IRQ_SOURCE_MASK)
}
