mod args;
mod error;

use core::{fmt, time::Duration};

use crate::{
  arch::aarch64::cpu::{current_el, trigger_breakpoint},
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
}

impl<'a> Shell<'a> {
  pub fn new(clock: &'a Clock) -> Self {
    Self { clock }
  }

  pub fn run(&self) -> ! {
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

  fn dispatch(&self, command: &str, args: &mut Args<'_>) -> CommandResult<()> {
    match command {
      "help" => {
        args.finish()?;
        self.help();
      }
      "cpu" => {
        args.finish()?;
        self.cpu();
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
      _ => self.not_found(command.as_bytes()),
    }

    Ok(())
  }

  fn cmd(&self, buf: &[u8]) {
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
    print!("Available commands: help, cpu, fault, uptime, sleep {{millis}}");
    #[cfg(feature = "qemu-virt")]
    print!(", uart");
    println!();
  }

  fn cpu(&self) {
    println!("Architecture: aarch64");
    println!("Exception level: EL{}", current_el());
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
