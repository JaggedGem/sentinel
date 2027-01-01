//! Configure the serial terminal and forward console traffic. DTR is the data terminal
//! ready signal.
//!
//! References
//! - [Linux terminal modes](https://man7.org/linux/man-pages/man3/termios.3.html#DESCRIPTION)
//! - [Polling and readiness](https://man7.org/linux/man-pages/man2/poll.2.html#DESCRIPTION)

#[cfg(test)]
mod tests;

use std::{
  io::{self, IsTerminal, Read, Write},
  os::fd::AsRawFd,
  time::{Duration, Instant},
};

use nix::{
  errno::Errno,
  fcntl::{FcntlArg, OFlag, fcntl},
  poll::{PollFd, PollFlags, poll},
  sys::termios::{self, SetArg, Termios},
  unistd,
};
use serialport::{DataBits, ErrorKind, FlowControl, Parity, SerialPort, StopBits, TTYPort};

pub const BAUD_RATE: u32 = 115_200;
const MONITOR_TIMEOUT: Duration = Duration::from_secs(5);

pub trait Link: Read + Write {
  fn set_io_timeout(&mut self, timeout: Duration) -> io::Result<()>;
}

pub fn open(device: &str) -> Result<TTYPort, String> {
  let port = serialport::new(device, BAUD_RATE)
    .data_bits(DataBits::Eight)
    .parity(Parity::None)
    .stop_bits(StopBits::One)
    .flow_control(FlowControl::None)
    .preserve_dtr_on_open()
    .open_native()
    .map_err(|error| {
      let help = match error.kind() {
        ErrorKind::Io(io::ErrorKind::NotFound) => {
          "Check that the USB-to-TTL adapter is connected and verify --port."
        }
        ErrorKind::Io(io::ErrorKind::PermissionDenied) => {
          "Check device permissions and group membership (typically uucp on Arch Linux)."
        }
        ErrorKind::NoDevice | ErrorKind::Io(io::ErrorKind::WouldBlock) => {
          "The serial port may be in use. Close other serial monitors and try again."
        }
        _ => "Check the serial device and adapter connection.",
      };
      format!("Could not open serial port {device} ({error}). {help}")
    })?;
  // Let serialport poll for readiness, then return partial writes without blocking in write(2).
  let fd = port.as_raw_fd();
  let flags = fcntl(fd, FcntlArg::F_GETFL)
    .map(OFlag::from_bits_truncate)
    .and_then(|flags| fcntl(fd, FcntlArg::F_SETFL(flags | OFlag::O_NONBLOCK)));
  flags.map_err(|error| format!("Could not set nonblocking I/O on {device} ({error})."))?;
  Ok(port)
}

impl Link for TTYPort {
  fn set_io_timeout(&mut self, timeout: Duration) -> io::Result<()> {
    self.set_timeout(timeout).map_err(io::Error::from)
  }
}

pub fn remaining(start: Instant, timeout: Duration) -> io::Result<Duration> {
  timeout
    .checked_sub(start.elapsed())
    .filter(|remaining| !remaining.is_zero())
    .ok_or_else(|| io::ErrorKind::TimedOut.into())
}

pub fn send(
  port: &mut impl Link,
  mut bytes: &[u8],
  start: Instant,
  timeout: Duration,
) -> io::Result<()> {
  while !bytes.is_empty() {
    port.set_io_timeout(remaining(start, timeout)?)?;
    match port.write(bytes) {
      Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
      Ok(written) => bytes = &bytes[written..],
      Err(error)
        if matches!(
          error.kind(),
          io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
        ) => {}
      Err(error) => return Err(error),
    }
  }
  Ok(())
}

pub fn describe_io_error(error: io::Error) -> String {
  match error.kind() {
    io::ErrorKind::BrokenPipe | io::ErrorKind::NotConnected | io::ErrorKind::NotFound => {
      format!("Serial device disconnected ({error}).")
    }
    io::ErrorKind::TimedOut => "Serial I/O timed out.".into(),
    _ => format!("Serial I/O failed ({error}). Check the adapter connection."),
  }
}

pub fn monitor(port: &mut TTYPort) -> Result<(), String> {
  eprintln!("Serial monitor open. Press Ctrl+] to exit.");
  let stdin = io::stdin();
  let input_fd = stdin.as_raw_fd();
  let _terminal = if stdin.is_terminal() {
    Some(
      RawTerminal::enable(input_fd)
        .map_err(|error| format!("Could not configure the local terminal ({error})."))?,
    )
  } else {
    None
  };
  monitor_io(port, input_fd).map_err(|error| format!("Serial monitor closed ({error})."))
}

fn monitor_io(port: &mut TTYPort, input_fd: i32) -> io::Result<()> {
  port.set_io_timeout(MONITOR_TIMEOUT)?;
  let mut stdout = io::stdout().lock();
  let mut fds = [
    PollFd::new(port.as_raw_fd(), PollFlags::POLLIN),
    PollFd::new(input_fd, PollFlags::POLLIN),
  ];
  let mut count = fds.len();
  let mut buffer = [0; 4096];
  loop {
    match poll(&mut fds[..count], -1) {
      Ok(_) => {}
      Err(Errno::EINTR) => continue,
      Err(error) => return Err(error.into()),
    }
    if fds[0].any().unwrap_or(false) {
      let read = match port.read(&mut buffer) {
        Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
        Ok(read) => read,
        Err(error)
          if matches!(
            error.kind(),
            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
          ) =>
        {
          0
        }
        Err(error) => return Err(error),
      };
      stdout.write_all(&buffer[..read])?;
      stdout.flush()?;
    }
    if count == 2 && fds[1].any().unwrap_or(false) {
      let read = match unistd::read(input_fd, &mut buffer) {
        Ok(read) => read,
        Err(Errno::EINTR | Errno::EAGAIN) => continue,
        Err(error) => return Err(error.into()),
      };
      if read == 0 {
        count = 1;
        continue;
      }
      let input = &buffer[..read];
      let exit = input.iter().position(|&byte| byte == 0x1d);
      send(
        port,
        &input[..exit.unwrap_or(read)],
        Instant::now(),
        MONITOR_TIMEOUT,
      )?;
      port.set_io_timeout(MONITOR_TIMEOUT)?;
      if exit.is_some() {
        return Ok(());
      }
    }
  }
}

struct RawTerminal {
  fd: i32,
  original: Termios,
}

impl RawTerminal {
  fn enable(fd: i32) -> nix::Result<Self> {
    let original = termios::tcgetattr(fd)?;
    let mut raw = original.clone();
    termios::cfmakeraw(&mut raw);
    termios::tcsetattr(fd, SetArg::TCSANOW, &raw)?;
    Ok(Self { fd, original })
  }
}

impl Drop for RawTerminal {
  fn drop(&mut self) {
    let _ = termios::tcsetattr(self.fd, SetArg::TCSANOW, &self.original);
  }
}
