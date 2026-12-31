//! Wait for READY, send the little-endian length, wait for OK and send raw bytes. BOOTING
//! acknowledges the handoff attempt.
//!
//! References
//! - [Receiver state transitions](../../../apps/sentinel-chainloader/src/main.rs#L33)
//! - [Receiver byte order](../../../apps/sentinel-chainloader/src/protocol.rs#L11)

#[cfg(test)]
mod tests;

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
