//! Run the shipping binary against an isolated Linux pseudo-terminal.
use pretty_assertions::assert_eq;
use serialport::{SerialPort, TTYPort};
use std::{
  io::{BufRead, BufReader, Read, Write},
  process::{Command, Stdio},
  time::Duration,
};

fn deploy() -> Command {
  Command::new(env!("CARGO_BIN_EXE_sentinel-deploy"))
}

#[test]
fn exit_codes_distinguish_help_usage_and_io_errors() {
  for (args, code) in [
    (vec!["--help"], 0),
    (vec!["--timeout", "0"], 2),
    (vec!["--image", "."], 1),
  ] {
    let output = deploy().args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(code));
    let bytes = if code == 0 {
      output.stdout
    } else {
      output.stderr
    };
    let expected = if code == 1 { "regular file" } else { "Usage:" };
    assert!(String::from_utf8(bytes).unwrap().contains(expected));
  }
}

#[test]
fn deploys_image_through_serial_device() {
  let (mut master, slave) = TTYPort::pair().unwrap();
  master.set_timeout(Duration::from_secs(5)).unwrap();
  let name = slave.name().unwrap();
  drop(slave);
  let image = tempfile::NamedTempFile::new().unwrap();
  let payload = b"\x00\xff\r\n\x1d";
  std::fs::write(image.path(), payload).unwrap();
  let mut child = deploy()
    .args(["--port", &name, "--image"])
    .arg(image.path())
    .args(["--timeout", "3"])
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  // Wait until the child has opened and configured the slave before sending READY.
  let mut diagnostics = BufReader::new(child.stderr.take().unwrap());
  let mut line = String::new();
  while !line.contains("Waiting for chainloader") {
    assert_ne!(diagnostics.read_line(&mut line).unwrap(), 0, "{line}");
  }
  master.write_all(b"READY\r\n").unwrap();
  let mut header = [0; 8];
  master.read_exact(&mut header).unwrap();
  assert_eq!(u64::from_le_bytes(header), payload.len() as u64);
  master.write_all(b"OK\r\n").unwrap();
  let mut received = [0; 5];
  master.read_exact(&mut received).unwrap();
  assert_eq!(&received, payload);
  master.write_all(b"BOOTING\r\n").unwrap();
  assert!(child.wait().unwrap().success());
}
