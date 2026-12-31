use super::*;
use pretty_assertions::assert_eq;
use std::os::unix::net::UnixStream;

#[test]
fn terminal_guard_restores_original_mode() {
  let (_master, slave) = TTYPort::pair().unwrap();
  let fd = slave.as_raw_fd();
  let mut initial = termios::tcgetattr(fd).unwrap();
  initial.local_flags.insert(termios::LocalFlags::ICANON);
  termios::tcsetattr(fd, SetArg::TCSANOW, &initial).unwrap();
  {
    let _guard = RawTerminal::enable(fd).unwrap();
    assert!(
      !termios::tcgetattr(fd)
        .unwrap()
        .local_flags
        .contains(termios::LocalFlags::ICANON)
    );
  }
  assert_eq!(termios::tcgetattr(fd).unwrap(), initial);
}

#[test]
fn monitor_forwards_only_bytes_before_escape() {
  let (mut master, mut slave) = TTYPort::pair().unwrap();
  master.set_timeout(Duration::from_secs(2)).unwrap();
  let (input, mut writer) = UnixStream::pair().unwrap();
  writer.write_all(b"ab\x1dignored").unwrap();
  monitor_io(&mut slave, input.as_raw_fd()).unwrap();
  let mut buf = [0; 32];
  let len = master.read(&mut buf).unwrap();
  assert_eq!(&buf[..len], b"ab");
}

#[test]
fn missing_device_and_io_diagnostics() {
  let d = tempfile::tempdir().unwrap();
  let device = d.path().join("missing");
  let message = open(device.to_str().unwrap()).unwrap_err();
  assert!(message.contains("Could not open serial port") && message.contains("missing"));
  for (kind, help) in [
    (io::ErrorKind::TimedOut, "timed out"),
    (io::ErrorKind::NotFound, "disconnected"),
    (io::ErrorKind::NotConnected, "disconnected"),
    (io::ErrorKind::InvalidData, "Check the adapter"),
  ] {
    assert!(describe_io_error(kind.into()).contains(help));
  }
}
