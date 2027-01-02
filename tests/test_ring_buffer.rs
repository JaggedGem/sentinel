use crate::sync::ring_buffer::RingBuffer;
use pretty_assertions::assert_eq;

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
