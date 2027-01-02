//! Select the kernel image and serial device, then optionally keep the console open.
//!
//! References
//! - [Deployment options](../../../README.md#build-deploy-and-open-the-console)

#[cfg(test)]
mod tests;

mod image;
mod protocol;
mod serial;

use std::{env, path::PathBuf, process::ExitCode, time::Duration};

const USAGE: &str = "Usage: cargo os-deploy [OPTIONS]

  --port <DEVICE>       Serial device (default /dev/ttyUSB0)
  --image <PATH>        Deploy an existing raw binary instead of building
  --timeout <SECONDS>   Positive whole seconds per protocol response (default 10)
  --monitor            Open the serial console after BOOTING (exit with Ctrl+])
  -h, --help           Show this help";

struct Options {
  port: String,
  image: Option<PathBuf>,
  timeout: Duration,
  monitor: bool,
}

impl Options {
  fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Option<Self>, String> {
    let mut options = Self {
      port: "/dev/ttyUSB0".into(),
      image: None,
      timeout: Duration::from_secs(10),
      monitor: false,
    };
    while let Some(arg) = args.next() {
      let mut value = || {
        args
          .next()
          .filter(|value| !value.is_empty() && !value.as_encoded_bytes().starts_with(b"-"))
          .ok_or_else(|| format!("Missing value for {}", arg.to_string_lossy()))
      };
      match arg.to_str() {
        Some("-h" | "--help") => return Ok(None),
        Some("--port") => {
          options.port = value()?
            .into_string()
            .map_err(|_| "The serial device path must be valid UTF-8".to_string())?;
        }
        Some("--image") => options.image = Some(value()?.into()),
        Some("--timeout") => {
          let seconds = value()?
            .to_str()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|&seconds| seconds > 0)
            .ok_or("Expected a positive whole number of seconds for --timeout")?;
          options.timeout = Duration::from_secs(seconds);
        }
        Some("--monitor") => options.monitor = true,
        _ => return Err(format!("Unknown argument {:?}", arg)),
      }
    }
    Ok(Some(options))
  }
}

fn run(options: Options) -> Result<(), String> {
  let image = match options.image {
    Some(path) => image::read(&path)?,
    None => image::build()?,
  };
  eprintln!(
    "Kernel image: {} bytes ({:.1} KiB)",
    image.len(),
    image.len() as f64 / 1024.0
  );
  eprintln!("Opening {} at {} baud...", options.port, serial::BAUD_RATE);
  let mut port = serial::open(&options.port)?;
  protocol::deploy(&mut port, &image, options.timeout).map_err(|error| {
    format!("{error} Restart the Raspberry Pi to get a fresh READY before retrying.")
  })?;
  if options.monitor {
    serial::monitor(&mut port)?;
  }
  Ok(())
}

fn main() -> ExitCode {
  match Options::parse(env::args_os().skip(1)) {
    Ok(Some(options)) => match run(options) {
      Ok(()) => ExitCode::SUCCESS,
      Err(error) => {
        eprintln!("Error: {error}");
        ExitCode::FAILURE
      }
    },
    Ok(None) => {
      println!("{USAGE}");
      ExitCode::SUCCESS
    }
    Err(error) => {
      eprintln!("Error: {error}\n\n{USAGE}");
      ExitCode::from(2)
    }
  }
}
