//! Wait for READY, send the little-endian length, wait for OK and send raw bytes. BOOTING
//! acknowledges the handoff attempt.
//!
//! References
//! - [Receiver state transitions](../../../apps/sentinel-chainloader/src/main.rs#L33)
//! - [Receiver byte order](../../../apps/sentinel-chainloader/src/protocol.rs#L11)

use std::{
  io,
  time::{Duration, Instant},
};

use sentinel_layout::{CHAINLOADER_ADDRESS, KERNEL_LOAD_ADDRESS};

use crate::serial::{BAUD_RATE, Link, describe_io_error, remaining, send};

pub const MAX_KERNEL_SIZE: u64 = (CHAINLOADER_ADDRESS - KERNEL_LOAD_ADDRESS) as u64;
const MAX_RESPONSE_LINE: usize = 64;

pub fn encode_size(size: u64) -> Result<[u8; 8], String> {
  match size {
    0 => Err("Kernel image is empty.".into()),
    1..=MAX_KERNEL_SIZE => Ok(size.to_le_bytes()),
    _ => Err(format!(
      "Kernel image is too large ({size} bytes, maximum {MAX_KERNEL_SIZE} bytes)."
    )),
  }
}

pub fn deploy(port: &mut impl Link, image: &[u8], timeout: Duration) -> Result<(), String> {
  let header = encode_size(image.len() as u64)?;
  eprintln!("Waiting for chainloader. Restart the Raspberry Pi if necessary.");
  wait_for(port, "READY", timeout)?;
  eprintln!("Chainloader ready.");
  eprintln!("Sending kernel header...");
  send(port, &header, Instant::now(), timeout)
    .map_err(|error| format!("Could not send kernel header. {}", describe_io_error(error)))?;
  wait_for(port, "OK", timeout)?;

  // 8N1 sends ten bits per byte. Allow twice the wire time plus time for the driver.
  let transfer_timeout = Duration::from_secs_f64(image.len() as f64 * 20.0 / f64::from(BAUD_RATE))
    + Duration::from_secs(5);
  eprintln!("Transferring kernel...");
  let start = Instant::now();
  send(port, image, start, transfer_timeout)
    .and_then(|()| port.set_io_timeout(remaining(start, transfer_timeout)?))
    .and_then(|()| port.flush())
    .map_err(|error| format!("Kernel transfer interrupted. {}", describe_io_error(error)))?;
  eprintln!("Transfer complete.");
  wait_for(port, "BOOTING", timeout)?;
  eprintln!("Chainloader acknowledged BOOTING and is attempting to launch SentinelOS.");
  Ok(())
}

fn wait_for(port: &mut impl Link, expected: &str, timeout: Duration) -> Result<(), String> {
  let start = Instant::now();
  let read_error = |error: io::Error| match error.kind() {
    io::ErrorKind::TimedOut => format!("Timed out waiting for {expected}."),
    _ => format!("Could not read {expected}. {}", describe_io_error(error)),
  };
  // Read exactly through the response so console bytes after BOOTING stay queued.
  let mut line = Vec::with_capacity(MAX_RESPONSE_LINE + 1);
  loop {
    port
      .set_io_timeout(remaining(start, timeout).map_err(read_error)?)
      .map_err(read_error)?;
    let mut byte = [0];
    match port.read(&mut byte) {
      Ok(0) => {
        return Err(format!(
          "Serial connection closed while waiting for {expected}."
        ));
      }
      Ok(_) => {}
      Err(error)
        if matches!(
          error.kind(),
          io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
        ) =>
      {
        continue;
      }
      Err(error) => return Err(read_error(error)),
    }
    if line.len() <= MAX_RESPONSE_LINE {
      line.push(byte[0]);
    }
    if byte[0] != b'\n' {
      continue;
    }
    let response = line.strip_suffix(b"\r\n");
    if response == Some(expected.as_bytes()) {
      return Ok(());
    }
    if expected != "READY" {
      return Err(match response {
        Some(b"ERROR") if expected == "OK" => {
          "Chainloader rejected the kernel size (ERROR).".into()
        }
        Some(response) => format!(
          "Expected {expected} from the chainloader, received {:?}.",
          String::from_utf8_lossy(response)
        ),
        None => format!("Expected {expected} from the chainloader, received a malformed line."),
      });
    }
    line.clear();
  }
}

#[cfg(test)]
mod tests {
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
      assert!(matches!(self.0.pop_front(), Some(Step::Flush)));
      Ok(())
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
}
