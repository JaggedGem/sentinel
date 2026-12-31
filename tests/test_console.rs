use crate::{
  kernel::console,
  loader,
  machine::mmio::*,
  platform::mmio::UART_BASE,
  protocol,
  shell::{args::Args, error::CommandError::*},
  uart,
};
use pretty_assertions::assert_eq;

// RX is a single-core kernel static. Keep each enqueue/drain cycle exclusive.
static RX_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn receive(bytes: &[u8]) {
  set(UART_BASE + 0x40, 16);
  RX.with_borrow_mut(|rx| rx.extend(bytes.iter().copied().map(u32::from)));
  uart::handle_interrupt();
}

#[test]
fn uart_configuration_fifo_limit_and_error_accounting() {
  let _guard = RX_LOCK.lock().unwrap();
  uart::init();
  uart::enable_rx_interrupts();
  assert_eq!(
    [0x24, 0x28, 0x2c, 0x30, 0x38].map(|off| get(UART_BASE + off)),
    [26, 3, 0x70, 0x301, 0x7d0]
  );
  let before = uart::rx_stats();
  set(UART_BASE + 0x40, 0);
  RX.with_borrow_mut(|rx| rx.extend([0x100, 0x200, 0x400, 0x841]));
  uart::handle_interrupt();
  assert_eq!(uart::try_read(), None);
  set(UART_BASE + 0x40, 0x410);
  uart::handle_interrupt();
  assert_eq!(get(UART_BASE + 0x44), 0x400);
  assert_eq!(uart::try_read(), Some(b'A'));
  receive(&[1; 33]);
  assert_eq!(RX.with_borrow(|q| q.len()), 1);
  for _ in 0..7 {
    receive(&[1; 32]);
  }
  uart::handle_interrupt();
  let stats = uart::rx_stats();
  assert_eq!(
    (
      stats.invalid_bytes - before.invalid_bytes,
      stats.overrun_events - before.overrun_events,
      stats.dropped_bytes - before.dropped_bytes
    ),
    (3, 1, 1)
  );
  for _ in 0..256 {
    assert_eq!(uart::try_read(), Some(1));
  }
  assert_eq!(uart::try_read(), None);
  uart::write_str("hi\n");
  uart::flush();
  assert_eq!(TX.take(), b"hi\r\n");
}

#[test]
fn console_filters_edits_and_echoes_even_at_capacity() {
  let _guard = RX_LOCK.lock().unwrap();
  receive(b"\x08\x01\xffabX\x7fc\x08~\rQ\n");
  let mut buf = [0; 2];
  assert_eq!(console::read_line(&mut buf), 2);
  assert_eq!(&buf, b"a~");
  assert_eq!(console::read_line(&mut []), 0);
  assert_eq!(TX.take(), b"ab\x08 \x08c\x08 \x08~\r\n\r\n");
}

#[test]
fn chainloader_reads_exact_binary_frames() {
  let _guard = RX_LOCK.lock().unwrap();
  receive(b"\x78\x56\x34\x12\x00\x00\x00\x01\x00\xff\r\n!");
  assert_eq!(protocol::receive_kernel_size(), 0x0100_0000_1234_5678);
  let mut dest = [42u8; 6];
  // The four inner bytes are exclusively owned, with a canary at each end.
  unsafe {
    protocol::receive_payload(dest[1..].as_mut_ptr().expose_provenance(), 4);
  }
  assert_eq!(dest, [42, 0, 255, 13, 10, 42]);
  assert_eq!(uart::try_read(), Some(b'!'));
}

#[test]
fn chainloader_relocation_limit() {
  let max = 0x0200_0000 - 0x80000;
  for n in [1, max] {
    assert!(loader::is_valid_kernel_size(n));
  }
  for n in [0, max + 1, u64::MAX] {
    assert!(!loader::is_valid_kernel_size(n));
  }
  assert!(std::panic::catch_unwind(|| loader::load_kernel(0)).is_err());
}

#[test]
fn shell_argument_errors_retain_parameter_names() {
  let mut a = Args::new("  set\t42 0 bad 256 extra ".split_ascii_whitespace());
  assert_eq!(a.required("command").unwrap(), "set");
  assert_eq!(a.parse::<u64>("n").unwrap(), 42);
  assert_eq!(a.parse_optional::<u32>("delay").unwrap(), Some(0));
  assert!(matches!(
    a.parse::<u32>("duration"),
    Err(InvalidArgument("duration"))
  ));
  assert!(matches!(
    a.parse_optional::<u8>("byte"),
    Err(InvalidArgument("byte"))
  ));
  assert!(matches!(a.finish(), Err(UnexpectedArgument)));
  assert_eq!(a.parse_optional::<u32>("n").unwrap(), None);
  assert!(matches!(a.required("x"), Err(MissingArgument("x"))));
  a.finish().unwrap();
}
