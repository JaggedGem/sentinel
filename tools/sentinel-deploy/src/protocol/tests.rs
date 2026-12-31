use pretty_assertions::assert_eq;
use std::{
  collections::VecDeque,
  io::{Read, Write},
};

use super::*;

const TIMEOUT: Duration = Duration::from_secs(1);
const PAYLOAD: &[u8] = &[0x00, 0xff, b'\r', b'\n'];
const HEADER: &[u8] = &[4, 0, 0, 0, 0, 0, 0, 0];

enum Step {
  Read(&'static [u8]),
  Write(&'static [u8]),
  ReadError(io::ErrorKind),
  WriteError(io::ErrorKind),
  Flush,
  FlushError,
}

struct Mock(VecDeque<Step>);

impl Mock {
  fn new(steps: impl Into<VecDeque<Step>>) -> Self {
    Self(steps.into())
  }

  fn done(&self) {
    assert!(self.0.is_empty(), "some I/O steps were skipped");
  }
}

impl Read for Mock {
  fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
    match self.0.pop_front() {
      Some(Step::Read(bytes)) => {
        let count = output.len().min(bytes.len());
        output[..count].copy_from_slice(&bytes[..count]);
        if count < bytes.len() {
          self.0.push_front(Step::Read(&bytes[count..]));
        }
        Ok(count)
      }
      Some(Step::ReadError(error)) => Err(error.into()),
      _ => panic!("unexpected read"),
    }
  }
}

impl Write for Mock {
  fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
    match self.0.pop_front() {
      Some(Step::Write(bytes)) => {
        assert!(buffer.starts_with(bytes));
        Ok(bytes.len())
      }
      Some(Step::WriteError(error)) => Err(error.into()),
      _ => panic!("unexpected write"),
    }
  }

  fn flush(&mut self) -> io::Result<()> {
    match self.0.pop_front() {
      Some(Step::Flush) => Ok(()),
      Some(Step::FlushError) => Err(io::ErrorKind::BrokenPipe.into()),
      _ => panic!("unexpected flush"),
    }
  }
}

impl Link for Mock {
  fn set_io_timeout(&mut self, timeout: Duration) -> io::Result<()> {
    assert!(!timeout.is_zero());
    Ok(())
  }
}

#[test]
fn encodes_size_as_eight_little_endian_bytes() {
  assert_eq!(
    encode_size(0x01_23_45_67).unwrap(),
    [0x67, 0x45, 0x23, 1, 0, 0, 0, 0]
  );
}

#[test]
fn validates_size_boundaries() {
  assert_eq!(encode_size(1).unwrap(), [1, 0, 0, 0, 0, 0, 0, 0]);
  assert_eq!(
    encode_size(MAX_KERNEL_SIZE).unwrap(),
    [0, 0, 0xf8, 1, 0, 0, 0, 0]
  );
  assert!(encode_size(0).unwrap_err().contains("empty"));
  assert!(
    encode_size(MAX_KERNEL_SIZE + 1)
      .unwrap_err()
      .contains("too large")
  );
}

#[test]
fn deploys_raw_bytes_after_ready_and_ok_and_leaves_console_output() {
  use Step::*;

  let mut port = Mock::new([
    Read(b"noise\r\nREADY\nREA"),
    Read(b"DY\r\n"),
    Write(&HEADER[..3]),
    Write(&HEADER[3..]),
    Read(b"OK\r\n"),
    Write(&PAYLOAD[..2]),
    WriteError(io::ErrorKind::Interrupted),
    Write(&PAYLOAD[2..]),
    Flush,
    Read(b"BOOTING\r\nconsole"),
  ]);
  deploy(&mut port, PAYLOAD, TIMEOUT).unwrap();
  let mut console = [0; 7];
  port.read_exact(&mut console).unwrap();
  assert_eq!(&console, b"console");
  port.done();
}

#[test]
fn handles_timeout_at_each_protocol_stage() {
  use Step::*;

  let timeout = || ReadError(io::ErrorKind::TimedOut);
  let scripts = [
    ("READY", vec![timeout()]),
    ("OK", vec![Read(b"READY\r\n"), Write(HEADER), timeout()]),
    (
      "BOOTING",
      vec![
        Read(b"READY\r\n"),
        Write(HEADER),
        Read(b"OK\r\n"),
        Write(PAYLOAD),
        Flush,
        timeout(),
      ],
    ),
  ];
  for (expected, steps) in scripts {
    let mut port = Mock::new(steps);
    assert_eq!(
      deploy(&mut port, PAYLOAD, TIMEOUT).unwrap_err(),
      format!("Timed out waiting for {expected}.")
    );
    port.done();
  }
}

#[test]
fn stops_before_payload_on_rejection_or_unexpected_response() {
  use Step::*;

  for (response, message) in [
    (b"ERROR\r\n".as_slice(), "rejected the kernel size"),
    (b"BOOTING\r\n".as_slice(), "received \"BOOTING\""),
    (b"OK\n".as_slice(), "malformed line"),
  ] {
    let mut port = Mock::new([Read(b"READY\r\n"), Write(HEADER), Read(response)]);
    assert!(
      deploy(&mut port, PAYLOAD, TIMEOUT)
        .unwrap_err()
        .contains(message)
    );
    port.done();
  }
}

#[test]
fn aborts_after_interrupted_payload_without_retransmission() {
  use Step::*;

  for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::TimedOut] {
    let mut port = Mock::new([
      Read(b"READY\r\n"),
      Write(HEADER),
      Read(b"OK\r\n"),
      Write(&PAYLOAD[..1]),
      WriteError(kind),
    ]);
    let error = deploy(&mut port, PAYLOAD, TIMEOUT).unwrap_err();
    assert!(error.contains("Kernel transfer interrupted"));
    port.done();
  }
}

#[test]
fn expired_deadline_stops_before_io() {
  let mut port = Mock::new([]);
  assert_eq!(
    wait_for(&mut port, "READY", Duration::ZERO).unwrap_err(),
    "Timed out waiting for READY."
  );
  assert_eq!(
    send(&mut port, HEADER, Instant::now(), Duration::ZERO)
      .unwrap_err()
      .kind(),
    io::ErrorKind::TimedOut
  );
  port.done();
}

#[test]
fn retries_transient_io_and_ignores_long_startup_lines() {
  use Step::*;
  let mut port = Mock::new([
    Read(&[b'x'; 128]),
    ReadError(io::ErrorKind::WouldBlock),
    ReadError(io::ErrorKind::Interrupted),
    Read(b"READY\r\nREADY\r\n"),
    WriteError(io::ErrorKind::WouldBlock),
    Write(HEADER),
  ]);
  wait_for(&mut port, "READY", TIMEOUT).unwrap();
  send(&mut port, HEADER, Instant::now(), TIMEOUT).unwrap();
  port.done();
}

#[test]
fn stops_on_eof_zero_write_or_disconnect() {
  use Step::*;
  for (step, message) in [
    (Read(b""), "closed"),
    (ReadError(io::ErrorKind::BrokenPipe), "disconnected"),
  ] {
    let mut port = Mock::new([step]);
    assert!(
      deploy(&mut port, PAYLOAD, TIMEOUT)
        .unwrap_err()
        .contains(message)
    );
    port.done();
  }
  let mut port = Mock::new([Read(b"READY\r\n"), Write(b"")]);
  assert!(
    deploy(&mut port, PAYLOAD, TIMEOUT)
      .unwrap_err()
      .contains("Could not send kernel header")
  );
  port.done();
}

#[test]
fn flush_failure_stops_before_boot_confirmation() {
  use Step::*;
  let mut port = Mock::new([
    Read(b"READY\r\n"),
    Write(HEADER),
    Read(b"OK\r\n"),
    Write(PAYLOAD),
    FlushError,
  ]);
  assert!(
    deploy(&mut port, PAYLOAD, TIMEOUT)
      .unwrap_err()
      .contains("transfer interrupted")
  );
  port.done();
}
