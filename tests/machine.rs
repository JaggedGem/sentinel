//! Deterministic single-core substitutes for the privileged CPU and devices.
pub mod exceptions {
  use std::cell::Cell;
  thread_local!(static MASKED: Cell<bool> = const { Cell::new(false) });
  pub fn irq_is_masked() -> bool {
    MASKED.get()
  }
  pub fn save_and_disable_irq() -> bool {
    MASKED.replace(true)
  }
  /// # Safety
  /// Restore the mask saved by the matching interrupt disable operation.
  pub unsafe fn restore_irq_mask(masked: bool) {
    MASKED.set(masked);
  }
}

pub mod timer {
  use std::cell::Cell;
  thread_local! {
    pub static NOW: Cell<u64> = const { Cell::new(0) };
    pub static STEP: Cell<u64> = const { Cell::new(0) };
    pub static HZ: Cell<u64> = const { Cell::new(1000) };
    pub static COMPARE: Cell<u64> = const { Cell::new(0) };
    pub static ENABLED: Cell<bool> = const { Cell::new(false) };
  }
  pub fn frequency() -> u64 {
    HZ.get()
  }
  pub fn counter() -> u64 {
    NOW.replace(NOW.get().wrapping_add(STEP.get()))
  }
  pub fn set_compare_value(value: u64) {
    COMPARE.set(value);
  }
  pub fn enable(enabled: bool) {
    ENABLED.set(enabled);
  }
  pub fn disable() {
    enable(false);
  }
  pub fn is_expired() -> bool {
    ENABLED.get() && NOW.get() >= COMPARE.get()
  }
}

pub mod watchdog {
  use super::timer;
  use std::cell::Cell;
  thread_local!(pub static FEED: Cell<Option<u64>> = const { Cell::new(None) });
  pub fn service() {
    if FEED.get().is_some_and(|d| d <= timer::NOW.get()) {
      FEED.set(None);
    }
  }
  pub fn next_feed_deadline() -> Option<u64> {
    FEED.get()
  }
}

pub mod cpu {
  use super::{exceptions, timer};
  pub fn wait_for_interrupt() {
    assert!(exceptions::irq_is_masked());
    assert!(timer::ENABLED.get(), "no scheduled wakeup");
    assert!(timer::COMPARE.get() > timer::NOW.get());
    timer::NOW.set(timer::COMPARE.get());
  }
  pub fn data_sync_barrier() {}
  pub fn instruction_sync_barrier() {}
  pub fn invalidate_tlb() {}

  pub fn current_el() -> u8 {
    1
  }

  pub fn read_mmfr0() -> u64 {
    0
  }

  // Keep simulated EL1 registers local to each host test thread.
  macro_rules! register {
    ($name:ident, $read:ident, $write:ident) => {
      thread_local! {
        static $name: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
      }
      pub fn $read() -> u64 {
        $name.get()
      }
      pub unsafe fn $write(value: u64) {
        $name.set(value);
      }
    };
  }

  register!(MAIR, read_mair, write_mair);
  register!(SCTLR, read_sctlr, write_sctlr);
  register!(TCR, read_tcr, write_tcr);
  register!(TTBR0, read_ttbr0, write_ttbr0);
  register!(TTBR1, read_ttbr1, write_ttbr1);

  pub fn data_cache_enabled() -> bool {
    false
  }
  /// # Safety
  /// This stub must never be called. The mock data cache is disabled.
  pub unsafe fn clean_invalidate_data_cache_line(_: usize) {
    unreachable!()
  }
  /// # Safety
  /// This stub must never be called. The mock data cache is disabled.
  pub unsafe fn invalidate_data_cache_line(_: usize) {
    unreachable!()
  }
  pub fn halt() -> ! {
    panic!("halt")
  }
}

pub mod mmio {
  use crate::platform::mmio::UART_BASE;
  use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
  };
  thread_local! {
    static REGISTERS: RefCell<HashMap<usize,u32>> = RefCell::default();
    pub static RX: RefCell<VecDeque<u32>> = RefCell::default();
    pub static TX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
  }
  pub fn set(address: usize, value: u32) {
    REGISTERS.with_borrow_mut(|regs| regs.insert(address, value));
  }
  pub fn get(address: usize) -> u32 {
    REGISTERS.with_borrow(|regs| regs[&address])
  }
  /// # Safety
  /// Use a simulated register address. The mock never dereferences the pointer.
  pub unsafe fn read_volatile(ptr: *const u32) -> u32 {
    let address = ptr.addr();
    if address == UART_BASE {
      return RX.with_borrow_mut(|rx| rx.pop_front().unwrap());
    }
    if address == UART_BASE + 0x18 {
      return if RX.with_borrow(VecDeque::is_empty) {
        16
      } else {
        0
      };
    }
    get(address)
  }
  /// # Safety
  /// Use a simulated register address. The mock never dereferences the pointer.
  pub unsafe fn write_volatile<T: Into<u32>>(ptr: *mut T, value: T) {
    let value = value.into();
    if ptr.addr() == UART_BASE {
      TX.with_borrow_mut(|tx| tx.push(value as u8));
    }
    set(ptr.addr(), value);
  }
}

// Only the board scenario accesses the static firmware mailbox. The IRQ mutex
// in the kernel assumes a single core, so serialize all callers on Linux.
pub static BOARD: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub mod bcm2835_mailbox {
  pub use crate::drivers::fifo::{BUFFER_WORDS, MailboxError};
  use crate::time::Clock;
  use std::cell::Cell;
  type Handler = fn(&mut [u32]) -> Result<(), MailboxError>;
  thread_local!(pub static REPLY: Cell<Handler> = const { Cell::new(|_|panic!("unexpected request")) });
  pub struct Mailbox;
  impl Mailbox {
    /// # Safety
    /// No additional requirements. The mock ignores the hardware configuration.
    pub const unsafe fn new(_: usize, _: u32, _: usize) -> Self {
      Self
    }
    pub fn exchange(
      &mut self,
      _: &Clock,
      channel: u32,
      words: &mut [u32],
    ) -> Result<(), MailboxError> {
      assert_eq!(channel, 8);
      REPLY.get()(words)
    }
  }
}
