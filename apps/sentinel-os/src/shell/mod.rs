mod args;
mod error;
#[cfg(feature = "rpi3")]
mod hardware;

use core::{fmt, time::Duration};

#[cfg(feature = "rpi3")]
use crate::drivers::bcm2835_pm::Watchdog;
use crate::{
  arch::aarch64::{
    cpu::{
      current_el, read_isar0, read_midr, read_mmfr0, read_mpidr, read_pfr0, trigger_breakpoint,
    },
    cpuid::{FpSupport, parse_isar0_crypto, parse_midr, parse_mmfr0, parse_mpidr, parse_pfr0},
  },
  console::read_line,
  print, println,
  shell::{
    args::Args,
    error::{CommandError, CommandResult},
  },
  time::Clock,
};

pub struct Shell<'a> {
  clock: &'a Clock,
  #[cfg(feature = "rpi3")]
  watchdog: &'a mut Watchdog,
}

impl<'a> Shell<'a> {
  pub fn new(clock: &'a Clock, #[cfg(feature = "rpi3")] watchdog: &'a mut Watchdog) -> Self {
    Self {
      clock,
      #[cfg(feature = "rpi3")]
      watchdog,
    }
  }

  pub fn run(&mut self) -> ! {
    loop {
      print!("sentinel> ");
      let mut buf = [0u8; 128];

      let written = read_line(&mut buf);

      let slice: &[u8] = &buf[..written];

      self.cmd(slice);

      println!()
    }
  }

  fn print_error(&self, error: CommandError) {
    match error {
      CommandError::MissingArgument(name) => {
        println!("Missing argument: {}", name);
      }
      CommandError::InvalidArgument(name) => {
        println!("Invalid argument: {}", name);
      }
      CommandError::UnexpectedArgument => {
        println!("Unexpected argument");
      }
      CommandError::OutOfRange(name) => {
        println!("Argument out of range: {}", name);
      }
    }
  }

  fn dispatch(&mut self, command: &str, args: &mut Args<'_>) -> CommandResult<()> {
    match command {
      "help" => {
        args.finish()?;
        self.help();
      }
      "cpu" => {
        args.finish()?;
        self.cpu();
      }
      "board" => {
        args.finish()?;
        self.board();
      }
      "sensors" => {
        args.finish()?;
        self.sensors();
      }
      "fault" => {
        args.finish()?;
        self.fault();
      }
      "sleep" => self.sleep(args)?,
      "uptime" => {
        args.finish()?;
        self.uptime();
      }
      #[cfg(feature = "qemu-virt")]
      "uart" => {
        args.finish()?;
        let stats = crate::drivers::uart::rx_stats();
        println!(
          "UART RX: {} dropped, {} invalid, {} overrun events",
          stats.dropped_bytes, stats.invalid_bytes, stats.overrun_events
        );
      }
      #[cfg(feature = "rpi3")]
      "reboot" => {
        args.finish()?;
        self.reboot();
      }
      #[cfg(feature = "rpi3")]
      "shutdown" => {
        args.finish()?;
        self.shutdown();
      }
      #[cfg(feature = "rpi3")]
      "halt" => {
        args.finish()?;
        self.halt();
      }
      #[cfg(feature = "rpi3")]
      "watchdog" => {
        args.finish()?;
        self.watchdog();
      }
      _ => self.not_found(command.as_bytes()),
    }

    Ok(())
  }

  fn cmd(&mut self, buf: &[u8]) {
    let input = match core::str::from_utf8(buf) {
      Ok(input) => input,
      Err(_) => {
        println!("Invalid UTF-8 input");
        return;
      }
    };

    let mut tokens = input.split_ascii_whitespace();

    let Some(command) = tokens.next() else {
      return;
    };

    let mut args = Args::new(tokens);

    let result = self.dispatch(command, &mut args);

    if let Err(error) = result {
      self.print_error(error);
    }
  }

  fn sleep(&self, args: &mut Args<'_>) -> CommandResult<()> {
    let millis = args.parse::<u64>("duration")?;

    args.finish()?;

    if millis > 60_000 {
      return Err(CommandError::OutOfRange("duration"));
    }

    self.clock.sleep(Duration::from_millis(millis));

    Ok(())
  }

  fn help(&self) {
    print!("Available commands: help, cpu, board, sensors, fault, uptime, sleep {{millis}}");
    #[cfg(feature = "qemu-virt")]
    print!(", uart");
    #[cfg(feature = "rpi3")]
    print!(", reboot, shutdown, halt, watchdog");
    println!();
  }

  fn cpu(&self) {
    let midr = parse_midr(read_midr());
    let mpidr = read_mpidr();
    let [aff3, aff2, aff1, aff0] = parse_mpidr(mpidr);
    let (fp, simd) = parse_pfr0(read_pfr0());
    let mmfr0 = read_mmfr0();
    let memory = parse_mmfr0(mmfr0);

    println!("Architecture: AArch64");
    println!(
      "Implementer: {} ({:#04x})",
      midr.implementer_name(),
      midr.implementer
    );
    println!(
      "Processor: {} (part {:#05x})",
      midr.processor_name(),
      midr.part_number
    );
    if midr.implementer == 0x41 {
      println!("CPU revision: r{}p{}", midr.variant, midr.revision);
    } else {
      println!(
        "CPU revision: variant {:#x}, revision {:#x}",
        midr.variant, midr.revision
      );
    }
    println!(
      "MIDR architecture: {} ({:#x})",
      midr.architecture_name(),
      midr.architecture
    );
    println!("Exception level: EL{}", current_el());
    println!(
      "CPU affinity (Aff3.Aff2.Aff1.Aff0): {aff3}.{aff2}.{aff1}.{aff0} (MPIDR {mpidr:#018x})"
    );
    println!("Architectural timer: {} Hz", self.clock.frequency());
    match memory.physical_address_bits {
      Some(bits) => println!("Physical address width: {bits} bits"),
      None => println!(
        "Physical address width: unknown (PARange {:#x})",
        mmfr0 & 0xf
      ),
    }
    print!("Stage 1 translation granules:");
    for (size, support) in memory.stage1_granules {
      let status = match support {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
      };
      print!(" {size} KiB ({status})");
    }
    println!();
    print_fp_support("Floating point", fp);
    print_fp_support("Advanced SIMD", simd);

    print!("Cryptographic extensions:");
    let mut any = false;
    for (name, supported) in parse_isar0_crypto(read_isar0()) {
      if supported {
        print!(" {name}");
        any = true;
      }
    }
    if !any {
      print!(" none");
    }
    println!();
  }

  #[cfg(feature = "rpi3")]
  fn board(&self) {
    hardware::print_board(self.clock);
  }

  #[cfg(feature = "rpi3")]
  fn sensors(&self) {
    hardware::print_sensors(self.clock);
  }

  #[cfg(feature = "qemu-virt")]
  fn board(&self) {
    use crate::platform;

    println!("Configured platform: {}", platform::NAME);
    println!("Configured RAM base: {:#010x}", platform::RAM_BASE);
    println!(
      "Configured PL011 UART: {:#010x}, {} Hz",
      platform::UART_BASE,
      platform::UART_CLOCK_HZ
    );
    println!("Detected RAM capacity: unavailable (no device-tree reader)");
  }

  #[cfg(feature = "qemu-virt")]
  fn sensors(&self) {
    println!("Hardware sensors: unavailable on QEMU virt");
  }

  fn fault(&self) {
    trigger_breakpoint();
  }

  fn uptime(&self) {
    println!("Uptime: {}", format_dhms(self.clock.uptime()));
  }

  fn not_found(&self, buf: &[u8]) {
    print!("Command \"");
    for byte in buf {
      print!("{}", *byte as char);
    }
    println!("\" was not found. Use \"help\" to see a list of available commands")
  }

  #[cfg(feature = "rpi3")]
  fn reboot(&mut self) -> ! {
    use crate::platform;

    platform::power::reboot(self.watchdog)
  }

  #[cfg(feature = "rpi3")]
  fn shutdown(&mut self) -> ! {
    use crate::platform;

    platform::power::shutdown(self.watchdog)
  }

  #[cfg(feature = "rpi3")]
  fn halt(&self) -> ! {
    use crate::platform;

    platform::power::halt(self.watchdog)
  }

  #[cfg(feature = "rpi3")]
  fn watchdog(&self) {
    println!(
      "Status: {}",
      if self.watchdog.is_running() {
        "Enabled"
      } else {
        "Disabled"
      }
    );
    println!("Configured timeout: {} ms", self.watchdog.timeout_millis());
    let remaining = self.watchdog.remaining_millis();

    match remaining {
      Some(val) => println!("Remaining time: {val} ms"),
      None => println!("Remaining time: N/A"),
    }
  }

  // todo: implement watchdog subcommands to enable/disable/feed/change timeout
}

fn print_fp_support(label: &str, support: FpSupport) {
  match support {
    FpSupport::Absent => println!("{label}: unsupported"),
    FpSupport::Present => println!("{label}: supported"),
    FpSupport::FullFp16 => println!("{label}: supported with FP16 arithmetic"),
    FpSupport::Reserved(value) => println!("{label}: unknown (encoding {value:#x})"),
  }
}

fn format_dhms(duration: Duration) -> impl fmt::Display {
  fmt::from_fn(move |formatter| {
    let total_secs = duration.as_secs();
    let days = total_secs / 86_400;
    let hours = (total_secs / 3_600) % 24;
    let minutes = (total_secs / 60) % 60;
    let seconds = total_secs % 60;

    write!(formatter, "{days:02}:{hours:02}:{minutes:02}:{seconds:02}")
  })
}
