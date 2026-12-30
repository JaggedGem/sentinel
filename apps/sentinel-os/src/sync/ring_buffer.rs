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

#[cfg(test)]
mod tests {
  use super::RingBuffer;

  #[test]
  fn empty_buffer() {
    let mut buffer = RingBuffer::<3>::new();
    assert!(buffer.is_empty());
    assert_eq!(buffer.try_pop(), None);
  }

  #[test]
  fn full_buffer_preserves_queued_bytes() {
    let mut buffer = RingBuffer::<2>::new();
    assert_eq!(buffer.try_push(1), Ok(()));
    assert_eq!(buffer.try_push(2), Ok(()));
    assert_eq!(buffer.try_push(3), Err(3));
    assert_eq!(buffer.try_pop(), Some(1));
    assert_eq!(buffer.try_pop(), Some(2));
    assert!(buffer.is_empty());
  }

  #[test]
  fn wraps_in_fifo_order() {
    let mut buffer = RingBuffer::<3>::new();
    for byte in 1..=3 {
      buffer.try_push(byte).unwrap();
    }
    assert_eq!(buffer.try_pop(), Some(1));
    assert_eq!(buffer.try_pop(), Some(2));
    buffer.try_push(4).unwrap();
    buffer.try_push(5).unwrap();
    for byte in 3..=5 {
      assert_eq!(buffer.try_pop(), Some(byte));
    }
    assert_eq!(buffer.try_pop(), None);
  }

  #[test]
  fn interleaved_pushes_and_pops() {
    let mut buffer = RingBuffer::<5>::new();
    buffer.try_push(0).unwrap();
    for byte in (1..=1024).map(|value| value as u8) {
      buffer.try_push(byte).unwrap();
      assert_eq!(buffer.try_pop(), Some(byte.wrapping_sub(1)));
    }
    assert_eq!(buffer.try_pop(), Some(0));
    assert!(buffer.is_empty());
  }

  #[test]
  fn zero_and_one_byte_capacity() {
    let mut empty = RingBuffer::<0>::new();
    assert_eq!(empty.try_push(1), Err(1));
    assert_eq!(empty.try_pop(), None);

    let mut single = RingBuffer::<1>::new();
    for byte in [1, 2] {
      assert_eq!(single.try_push(byte), Ok(()));
      assert_eq!(single.try_push(0), Err(0));
      assert_eq!(single.try_pop(), Some(byte));
    }
  }
}
