use super::*;
use pretty_assertions::assert_eq;
use std::{ffi::OsString, os::unix::ffi::OsStringExt};

fn parse(args: &[&str]) -> Result<Option<Options>, String> {
  Options::parse(args.iter().map(OsString::from))
}

#[test]
fn defaults_and_overrides() {
  let o = parse(&[]).unwrap().unwrap();
  assert_eq!(
    (o.port.as_str(), o.image, o.timeout, o.monitor),
    ("/dev/ttyUSB0", None, Duration::from_secs(10), false)
  );
  let o = parse(&[
    "--monitor",
    "--image",
    "kernel 8.img",
    "--timeout",
    "23",
    "--port",
    "tty",
  ])
  .unwrap()
  .unwrap();
  assert_eq!(
    (o.port.as_str(), o.image, o.timeout, o.monitor),
    (
      "tty",
      Some("kernel 8.img".into()),
      Duration::from_secs(23),
      true
    )
  );
  for flag in ["-h", "--help"] {
    assert!(parse(&[flag]).unwrap().is_none());
  }
}

#[test]
fn bad_options_fail_before_io() {
  for flag in ["--port", "--image", "--timeout"] {
    for args in [vec![flag], vec![flag, ""], vec![flag, "--monitor"]] {
      assert_eq!(
        parse(&args).err(),
        Some(format!("Missing value for {flag}"))
      );
    }
  }
  for timeout in ["0", "1.5", "x", "18446744073709551616"] {
    assert!(
      parse(&["--timeout", timeout])
        .err()
        .unwrap()
        .contains("positive whole")
    );
  }
  assert!(
    parse(&["--unknown"])
      .err()
      .unwrap()
      .contains("Unknown argument")
  );
}

#[test]
fn image_path_may_contain_non_utf8_bytes() {
  let path = OsString::from_vec(vec![255]);
  let o = Options::parse(["--image".into(), path.clone()].into_iter())
    .unwrap()
    .unwrap();
  assert_eq!(o.image, Some(PathBuf::from(&path)));
  assert!(
    Options::parse(["--port".into(), path].into_iter())
      .err()
      .unwrap()
      .contains("UTF-8")
  );
}
