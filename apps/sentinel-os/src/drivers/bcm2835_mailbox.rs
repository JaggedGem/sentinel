//! Exchange shared-buffer addresses with VideoCore. Mailbox 1 sends requests and mailbox 0
//! receives replies. The low four address bits carry the channel number.
//!
//! References
//! - [Raspberry Pi mailbox read and write procedure](https://github.com/raspberrypi/firmware/wiki/Accessing-mailboxes#general-procedure)
//! - [Raspberry Pi mailbox FULL and EMPTY status masks](https://github.com/raspberrypi/firmware/wiki/Accessing-mailboxes#sample-code)
//! - [Firmware mailbox messages and buffer contents](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#:~:text=Mailbox%20messages)

use sentinel_bitops::BitOps;

use core::{
  cell::UnsafeCell,
  hint::spin_loop,
  ptr::{read_volatile, write_volatile},
  time::Duration,
};

use crate::{
  arch::aarch64::{cpu, timer},
  time::Clock,
};

const STATUS_FULL_INDEX: u32 = 31;
const STATUS_EMPTY_INDEX: u32 = 30;

const MAIL0_READ: usize = 0x00;
const MAIL0_STATUS: usize = 0x18;
const MAIL1_WRITE: usize = 0x20;
const MAIL1_STATUS: usize = 0x38;
const CHANNEL_MASK: u32 = sentinel_bitops::field_mask!(u32, 0, 4);
const TIMEOUT: Duration = Duration::from_millis(100);

// Cortex-A53 data cache lines are 64 bytes. A whole number of private cache
// lines also satisfies the firmware's 16-byte message alignment.
const CACHE_LINE_BYTES: usize = 64;
pub const BUFFER_WORDS: usize = 64;

#[repr(C, align(64))]
struct MessageBuffer([u32; BUFFER_WORDS]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxError {
  InvalidMessage,
  BufferOutsideRam,
  WriteTimeout,
  ResponseTimeout,
  PreviousResponsePending,
}

pub struct Mailbox {
  base: usize,
  ram_bus_alias: u32,
  ram_limit: usize,
  pending: Option<u32>,
  buffer: UnsafeCell<MessageBuffer>,
}

impl Mailbox {
  /// # Safety
  /// Keep one instance per FIFO pair at a fixed address for the lifetime of
  /// the kernel. The base must map the mailbox MMIO and the buffer must be
  /// identity-mapped below ram_limit with the given VideoCore alias. The CPU
  /// must use 64-byte data cache lines.
  pub const unsafe fn new(base: usize, ram_bus_alias: u32, ram_limit: usize) -> Self {
    Self {
      base,
      ram_bus_alias,
      ram_limit,
      pending: None,
      buffer: UnsafeCell::new(MessageBuffer([0; BUFFER_WORDS])),
    }
  }

  /// A timeout after submission leaves the buffer owned by firmware.
  /// A later call must collect that response before overwriting the buffer.
  pub fn exchange(
    &mut self,
    clock: &Clock,
    channel: u32,
    words: &mut [u32],
  ) -> Result<(), MailboxError> {
    if channel > CHANNEL_MASK || words.is_empty() || words.len() > BUFFER_WORDS {
      return Err(MailboxError::InvalidMessage);
    }
    let buffer = self.buffer.get().cast::<u32>();
    let address = buffer.addr();
    if address >= self.ram_limit || size_of::<MessageBuffer>() > self.ram_limit - address {
      return Err(MailboxError::BufferOutsideRam);
    }
    // BCM2837 exposes ARM RAM to VideoCore through an uncached bus alias.
    // The aligned address leaves the low nibble free for the channel.
    let mut message = address as u32;
    message.set_mask(self.ram_bus_alias);
    message.set_mask(channel);
    let start = timer::counter();
    let ticks = clock.duration_to_ticks(TIMEOUT);

    if let Some(pending) = self.pending {
      // The previous request can still write here after a timeout. Reclaim the
      // static buffer only after receiving the exact outstanding reply.
      self
        .wait_for_reply(pending, start, ticks)
        .ok_or(MailboxError::PreviousResponsePending)?;
      self.pending = None;
      cpu::data_sync_barrier();
    }

    for (index, &word) in words.iter().enumerate() {
      unsafe { write_volatile(buffer.add(index), word) };
    }

    let cached = cpu::data_cache_enabled();
    let cache_lines = (address..address + size_of_val(words)).step_by(CACHE_LINE_BYTES);
    if cached {
      for line in cache_lines.clone() {
        unsafe { cpu::clean_invalidate_data_cache_line(line) };
      }
    }
    // Finish ARM stores and cache maintenance before notifying VideoCore.
    cpu::data_sync_barrier();

    loop {
      if timer::counter().wrapping_sub(start) >= ticks {
        return Err(MailboxError::WriteTimeout);
      }
      if !self.read(MAIL1_STATUS).get_bit::<STATUS_FULL_INDEX>() {
        break;
      }
      spin_loop();
    }
    self.pending = Some(message);
    unsafe { crate::mmio::write_volatile((self.base + MAIL1_WRITE) as *mut u32, message) };

    self
      .wait_for_reply(message, start, ticks)
      .ok_or(MailboxError::ResponseTimeout)?;
    self.pending = None;

    // Observe the FIFO read before touching RAM. Drop any cache lines filled
    // while VideoCore owned them, then wait for invalidation before reading.
    cpu::data_sync_barrier();
    if cached {
      for line in cache_lines {
        unsafe { cpu::invalidate_data_cache_line(line) };
      }
      cpu::data_sync_barrier();
    }
    for (index, word) in words.iter_mut().enumerate() {
      *word = unsafe { read_volatile(buffer.add(index)) };
    }
    Ok(())
  }

  fn read(&self, offset: usize) -> u32 {
    unsafe { crate::mmio::read_volatile((self.base + offset) as *const u32) }
  }

  fn wait_for_reply(&self, message: u32, start: u64, ticks: u64) -> Option<()> {
    // The kernel owns this FIFO. Ignore messages for other channels or buffers.
    while timer::counter().wrapping_sub(start) < ticks {
      if !self.read(MAIL0_STATUS).get_bit::<STATUS_EMPTY_INDEX>()
        && self.read(MAIL0_READ) == message
      {
        return Some(());
      }
      spin_loop();
    }
    None
  }
}
