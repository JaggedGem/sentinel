//! Format independent firmware readings so a failed sensor query can be reported alongside
//! successful results.
//!
//! References
//! - [Board and sensor checks](../../../../README.md#verify-hardware-information)
//! - [Firmware readings](../platform/rpi3/hardware.rs#L118)

use core::fmt::{self, Display};

use crate::{
  firmware::rpi_property::PropertyError,
  platform::{
    hardware::{self, MemoryInfo},
    revision::{BoardRevision, manufacturer_name, model_name},
  },
  println,
  time::Clock,
};

pub fn print_board(clock: &Clock) {
  let board = hardware::board_info(clock);
  match board.revision {
    Ok((raw, revision)) => {
      println!("Board revision code: {raw:#010x}");
      print_revision(revision);
    }
    Err(error) => {
      println!("Board revision code: unavailable ({error})");
      println!("Board model, SoC, PCB revision, manufacturer and installed RAM: unavailable");
    }
  }
  print_value("Firmware board model ID", board.firmware_model, |value| {
    fmt::from_fn(move |f| write!(f, "{value:#010x}"))
  });
  print_value("Board serial", board.serial, |serial| {
    fmt::from_fn(move |f| write!(f, "{serial:#018x}"))
  });
  print_value("ARM-accessible memory", board.arm_memory, format_region);
  print_value("VideoCore memory", board.videocore_memory, format_region);
  print_value("Firmware revision", board.firmware_revision, |revision| {
    fmt::from_fn(move |f| write!(f, "{revision:#010x}"))
  });
}

fn print_revision(revision: BoardRevision) {
  match revision {
    BoardRevision::New(revision) => {
      print_code("Board model", model_name(revision.model), revision.model);
      print_code("SoC", revision.soc_name(), revision.processor);
      match revision.pcb_version() {
        Some(version) => println!("PCB revision: {version} (new-style field {})", revision.pcb),
        None => println!("PCB revision: new-style field {}", revision.pcb),
      }
      print_code(
        "Manufacturer",
        manufacturer_name(revision.manufacturer),
        revision.manufacturer,
      );
      match revision.ram_mib() {
        Some(mib) => println!("Installed RAM: {mib} MiB (board revision)"),
        None => println!(
          "Installed RAM: unspecified (revision memory code {:#x})",
          revision.memory
        ),
      }
    }
    BoardRevision::Legacy(revision) => {
      print_code("Board model", model_name(revision.model), revision.model);
      println!("SoC: BCM2835");
      println!("PCB revision: {} (legacy)", revision.pcb);
      println!("Manufacturer: {}", revision.manufacturer);
      match revision.ram_mib {
        Some(mib) => println!("Installed RAM: {mib} MiB (board revision)"),
        None => println!("Installed RAM: 256 or 512 MiB (board revision)"),
      }
    }
    BoardRevision::UnknownLegacy => {
      println!("PCB revision: unknown legacy code");
      println!("Board model, SoC, manufacturer and installed RAM: unavailable");
    }
  }
}

fn print_code(label: &str, name: Option<&str>, code: u8) {
  println!("{label}: {} (code {code:#04x})", name.unwrap_or("unknown"));
}

fn format_region(region: MemoryInfo) -> impl Display {
  fmt::from_fn(move |f| {
    write!(f, "base {:#010x}, {} bytes", region.base, region.size_bytes)?;
    if region.size_bytes.is_multiple_of(1 << 20) {
      write!(f, " ({} MiB)", region.size_bytes >> 20)?;
    }
    Ok(())
  })
}

pub fn print_sensors(clock: &Clock) {
  let readings = hardware::sensors(clock);
  print_value(
    "SoC temperature",
    readings.temperature_millicelsius,
    |value| {
      fmt::from_fn(move |f| {
        let magnitude = value.unsigned_abs();
        let sign = if value < 0 { "-" } else { "" };
        write!(f, "{sign}{}.{:03} C", magnitude / 1000, magnitude % 1000)
      })
    },
  );
  print_value(
    "ARM clock requested",
    readings.requested_clock_hz,
    format_clock,
  );
  print_value(
    "ARM clock measured",
    readings.measured_clock_hz,
    format_clock,
  );
  print_value("ARM clock minimum", readings.min_clock_hz, format_clock);
  print_value("ARM clock maximum", readings.max_clock_hz, format_clock);

  match readings.throttled {
    Ok(status) => {
      println!("Throttle status: {:#010x}", status.0);
      for (label, active, occurred) in status.flags() {
        println!(
          "  {label}: active {}, has occurred {}",
          yes_no(active),
          yes_no(occurred)
        );
      }
    }
    Err(error) => println!("Throttle status: unavailable ({error})"),
  }

  for (label, voltage) in readings.voltages_microvolts {
    print_value(
      fmt::from_fn(|f| write!(f, "{label} voltage")),
      voltage,
      |value| fmt::from_fn(move |f| write!(f, "{}.{:06} V", value / 1_000_000, value % 1_000_000)),
    );
  }
}

fn format_clock(hz: u32) -> impl Display {
  fmt::from_fn(move |f| write!(f, "{}.{:06} MHz", hz / 1_000_000, hz % 1_000_000))
}

fn yes_no(value: bool) -> &'static str {
  if value { "yes" } else { "no" }
}

fn print_value<T, D: Display>(
  label: impl Display,
  value: Result<T, PropertyError>,
  format: impl FnOnce(T) -> D,
) {
  match value {
    Ok(value) => println!("{label}: {}", format(value)),
    Err(error) => println!("{label}: unavailable ({error})"),
  }
}
