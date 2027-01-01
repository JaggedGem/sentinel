//! A bounded first-in, first-out (FIFO) byte queue. Tracking length distinguishes full from
//! empty when head and tail coincide.
//!
//! References
//! - [Serial receive producer](../drivers/uart.rs#L215)
//! - [Queue consumer](../drivers/uart.rs#L248)

/// A fixed-capacity byte FIFO. Shared callers must serialize access.
pub struct RingBuffer<const N: usize> {
  bytes: [u8; N],
  head: usize,
  tail: usize,
  len: usize,
}

impl<const N: usize> RingBuffer<N> {
  pub const fn new() -> Self {
    Self {
      bytes: [0; N],
      head: 0,
      tail: 0,
      len: 0,
    }
  }

  pub fn is_empty(&self) -> bool {
    self.len == 0
  }

  pub fn try_push(&mut self, value: u8) -> Result<(), u8> {
    if self.len == N {
      return Err(value);
    }

    self.bytes[self.tail] = value;
    self.tail = (self.tail + 1) % N;
    self.len += 1;
    Ok(())
  }

  pub fn try_pop(&mut self) -> Option<u8> {
    if self.is_empty() {
      return None;
    }

    let value = self.bytes[self.head];
    self.head = (self.head + 1) % N;
    self.len -= 1;
    Some(value)
  }
}
