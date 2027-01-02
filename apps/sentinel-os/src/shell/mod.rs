//! Dispatch commands from the serial console. Board-specific commands are selected at build
//! time. The Power State Coordination Interface (PSCI) reports its version as two 16-bit fields.
//!
//! References
//! - [Line editing](../console.rs#L12)
//! - [Hardware command checks](../../../../README.md#verify-hardware-information)

use sentinel_bitops::BitOps;

mod args;
mod error;
#[cfg(feature = "rpi3")]
mod hardware;

use alloc::vec::Vec;
use core::{fmt, hint::black_box, time::Duration};

use crate::{
  arch::aarch64::{
    cpu::{
      self, current_el, read_isar0, read_midr, read_mmfr0, read_mpidr, read_pfr0,
      trigger_breakpoint,
    },
    cpuid::{
      FpSupport, MMFR0_PARANGE, parse_isar0_crypto, parse_midr, parse_mmfr0, parse_mpidr,
      parse_pfr0,
    },
  },
  byte_size::ByteSize,
  console::read_line,
  memory::heap,
  platform::{self, watchdog},
  print, println,
  shell::{
    args::Args,
    error::{CommandError, CommandResult},
  },
  time::Clock,
};

enum CommandHandler<'a> {
  Simple(fn(&Shell<'a>)),
  WithArgs(fn(&mut Shell<'a>, &mut Args<'_>) -> CommandResult<()>),
}

struct Command<'a> {
  usage: &'static str,
  description: &'static str,
  handler: CommandHandler<'a>,
}

impl<'a> Command<'a> {
  const fn simple(usage: &'static str, description: &'static str, handler: fn(&Shell<'a>)) -> Self {
    Self {
      usage,
      description,
      handler: CommandHandler::Simple(handler),
    }
  }

  const fn with_args(
    usage: &'static str,
    description: &'static str,
    handler: fn(&mut Shell<'a>, &mut Args<'_>) -> CommandResult<()>,
  ) -> Self {
    Self {
      usage,
      description,
      handler: CommandHandler::WithArgs(handler),
    }
  }

  fn find<'commands>(commands: &'commands [Self], name: &str) -> Option<&'commands Self> {
    commands
      .iter()
      .find(|command| command.usage.split_ascii_whitespace().next() == Some(name))
  }

  fn run(&self, shell: &mut Shell<'a>, args: &mut Args<'_>) -> CommandResult<()> {
    match self.handler {
      CommandHandler::Simple(handler) => {
        args.finish()?;
        handler(shell);
        Ok(())
      }
      CommandHandler::WithArgs(handler) => handler(shell, args),
    }
  }

  fn print_list(commands: &[Self]) {
    let width = commands
      .iter()
      .map(|command| command.usage.len())
      .max()
      .unwrap_or(0);
    for command in commands {
      println!("  {:<width$}  {}", command.usage, command.description);
    }
  }
}

pub struct Shell<'a> {
  clock: &'a Clock,
}

impl<'a> Shell<'a> {
  const COMMANDS: &'a [Command<'a>] = &[
    Command::simple("help", "Show this command list", Shell::help),
    Command::simple("cpu", "Show CPU information", Shell::cpu),
    Command::simple("board", "Show board information", Shell::board),
    Command::simple("sensors", "Show hardware sensor readings", Shell::sensors),
    Command::simple("uptime", "Show time since boot", Shell::uptime),
    Command::with_args(
      "sleep <millis>",
      "Pause the shell for up to 60 seconds",
      Shell::sleep,
    ),
    Command::with_args(
      "fault [subcommand]",
      "Trigger a fatal exception (default: breakpoint)",
      Shell::fault,
    ),
    Command::simple("uart", "Show UART receive statistics", Shell::uart),
    Command::with_args(
      "heap [test]",
      "Show heap usage or run the allocation self-test",
      Shell::heap_command,
    ),
    Command::with_args(
      "reboot [millis]",
      "Restart after an optional delay",
      |shell, args| shell.reboot(args)?,
    ),
    Command::with_args(
      "shutdown [millis]",
      "Shut down after an optional delay",
      |shell, args| shell.shutdown(args)?,
    ),
    Command::simple("halt", "Halt the CPU", |shell| shell.halt()),
    #[cfg(feature = "rpi3")]
    Command::with_args(
      "watchdog [subcommand]",
      "Show or manage the watchdog",
      Shell::watchdog_command,
    ),
    Command::simple(
      "platform",
      "Show host platform information",
      Shell::platform,
    ),
  ];

  const FAULT_COMMANDS: &'a [Command<'a>] = &[
    Command::simple("help", "List fault triggers", Shell::fault_help),
    Command::simple("breakpoint", "Trigger a breakpoint", |_| {
      trigger_breakpoint()
    }),
    Command::simple("read", "Read an unmapped page", |_| cpu::fault_read()),
    Command::simple("write", "Write an unmapped page", |_| cpu::fault_write()),
    Command::simple(
      "execute",
      "Fetch an instruction from an unmapped page",
      |_| cpu::fault_execute(),
    ),
    Command::simple(
      "execute-never",
      "Execute RET in writable, non-executable data",
      |_| {
        if let Err(message) = cpu::fault_execute_never() {
          println!("{}", message);
        }
      },
    ),
    Command::simple("permission", "Write to read-only kernel text", |_| {
      cpu::fault_permission()
    }),
    Command::simple("alignment", "Perform a misaligned exclusive load", |_| {
      cpu::fault_alignment()
    }),
    Command::simple("out-of-range", "Read beyond the 32-bit VA range", |_| {
      cpu::fault_out_of_range()
    }),
  ];

  #[cfg(feature = "rpi3")]
  const WATCHDOG_COMMANDS: &'a [Command<'a>] = &[
    Command::simple(
      "help",
      "List available watchdog subcommands",
      Shell::watchdog_help,
    ),
    Command::simple(
      "status",
      "Show the current status (default)",
      Shell::watchdog,
    ),
    Command::simple("enable", "Start the watchdog timer", |_| {
      watchdog::enable();
    }),
    Command::simple("disable", "Stop the watchdog timer", |_| {
      watchdog::disable();
    }),
    Command::simple("feed", "Reload the watchdog timer", |_| {
      watchdog::feed();
    }),
    Command::with_args(
      "timeout <millis>",
      "Set the watchdog timeout",
      Shell::watchdog_timeout,
    ),
  ];

  pub fn new(clock: &'a Clock) -> Self {
    Self { clock }
  }

  pub fn run(&mut self) -> ! {
    loop {
      watchdog::service();

      print!("sentinel> ");
      let mut buf = [0u8; 128];

      let written = read_line(&mut buf);

      let slice: &[u8] = &buf[..written];

      self.cmd(slice);

      watchdog::service();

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
    if let Some(command) = Command::find(Self::COMMANDS, command) {
      return command.run(self, args);
    }

    self.not_found(command.as_bytes());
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

  fn sleep(&mut self, args: &mut Args<'_>) -> CommandResult<()> {
    let millis = args.parse::<u64>("duration")?;

    args.finish()?;

    if millis > 60_000 {
      return Err(CommandError::OutOfRange("duration"));
    }

    self.clock.sleep(Duration::from_millis(millis));

    Ok(())
  }

  fn help(&self) {
    println!("Commands");
    Command::print_list(Self::COMMANDS);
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
        mmfr0.get_field::<{ MMFR0_PARANGE.offset }, { MMFR0_PARANGE.width }>()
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
      platform::mmio::UART_BASE,
      platform::UART_CLOCK_HZ
    );
    println!("Detected RAM capacity: unavailable (no device-tree reader)");
  }

  #[cfg(feature = "qemu-virt")]
  fn sensors(&self) {
    println!("Hardware sensors: unavailable on QEMU virt");
  }

  fn uart(&self) {
    let stats = crate::drivers::uart::rx_stats();
    println!(
      "UART RX: {} dropped, {} invalid, {} overrun events",
      stats.dropped_bytes, stats.invalid_bytes, stats.overrun_events
    );
  }

  fn heap_command(&mut self, args: &mut Args<'_>) -> CommandResult<()> {
    match args.next() {
      None => print_heap_stats(),
      Some("test") => {
        args.finish()?;
        let before = heap::stats();
        let result = exercise_heap();
        let after = heap::stats();
        if before != after {
          println!("Heap self-test failed: heap statistics changed");
          println!("  Before {before:?}");
          println!("  After  {after:?}");
        } else {
          match result {
            Ok(()) => println!("Heap self-test passed"),
            Err(error) => println!("Heap self-test failed: {error}"),
          }
        }
      }
      Some(_) => return Err(CommandError::InvalidArgument("heap subcommand")),
    }
    Ok(())
  }

  fn fault_help(&self) {
    println!("Fault subcommands (triggers halt the kernel)");
    Command::print_list(Self::FAULT_COMMANDS);
  }

  #[cfg(feature = "rpi3")]
  fn watchdog_help(&self) {
    println!("Watchdog subcommands");
    Command::print_list(Self::WATCHDOG_COMMANDS);
  }

  fn fault(&mut self, args: &mut Args<'_>) -> CommandResult<()> {
    let name = args.next().unwrap_or("breakpoint");
    let command = Command::find(Self::FAULT_COMMANDS, name)
      .ok_or(CommandError::InvalidArgument("fault subcommand"))?;
    command.run(self, args)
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

  fn reboot(&mut self, args: &mut Args<'_>) -> CommandResult<!> {
    let millis = args.parse_optional::<u64>("duration")?.unwrap_or(0);
    args.finish()?;

    if millis > 60_000 {
      return Err(CommandError::OutOfRange("duration"));
    }

    self.clock.sleep(Duration::from_millis(millis));
    crate::platform::power::reboot()
  }

  fn shutdown(&mut self, args: &mut Args<'_>) -> CommandResult<!> {
    let millis = args.parse_optional::<u64>("duration")?.unwrap_or(0);
    args.finish()?;

    if millis > 60_000 {
      return Err(CommandError::OutOfRange("duration"));
    }

    self.clock.sleep(Duration::from_millis(millis));

    crate::platform::power::shutdown()
  }

  fn halt(&self) -> ! {
    use crate::platform;

    platform::power::halt()
  }

  #[cfg(feature = "rpi3")]
  fn watchdog_command(&mut self, args: &mut Args<'_>) -> CommandResult<()> {
    let name = args.next().unwrap_or("status");
    let command = Command::find(Self::WATCHDOG_COMMANDS, name)
      .ok_or(CommandError::InvalidArgument("watchdog subcommand"))?;
    command.run(self, args)
  }

  #[cfg(feature = "rpi3")]
  fn watchdog_timeout(&mut self, args: &mut Args<'_>) -> CommandResult<()> {
    let millis = args.parse::<u32>("millis")?;
    args.finish()?;
    watchdog::set_timeout(millis).map_err(|_| CommandError::OutOfRange("millis"))
  }

  #[cfg(feature = "rpi3")]
  fn watchdog(&self) {
    use crate::platform::watchdog::WatchdogStatus;

    match watchdog::status() {
      WatchdogStatus::Uninitialized => {
        println!("Status: Uninitialized");
      }
      WatchdogStatus::Disabled { timeout_millis } => {
        println!("Status: Disabled");
        println!("Configured timeout: {} ms", timeout_millis);
      }
      WatchdogStatus::Enabled {
        timeout_millis,
        remaining_millis,
        next_feed_in_ticks,
      } => {
        println!("Status: Enabled");
        println!("Configured timeout: {} ms", timeout_millis);
        println!("Remaining time: {} ms", remaining_millis);
        println!(
          "Next feed in: {} ms",
          self.clock.ticks_to_duration(next_feed_in_ticks).as_millis()
        );
      }
    }
  }

  fn platform(&self) {
    println!("Platform: {}", platform::NAME);
    println!("Interrupt controller: {}", platform::INTERRUPT_CONTROLLER);
    #[cfg(feature = "rpi3")]
    println!("Power management: {}", platform::POWER_MANAGEMENT);

    #[cfg(feature = "qemu-virt")]
    {
      use crate::drivers::psci;
      use sentinel_bitops::BitField;

      const VERSION_MAJOR: BitField = BitField::new(16, 16);
      const VERSION_MINOR: BitField = BitField::new(0, 16);

      match psci::version() {
        Ok(version) => println!(
          "Power management: {} v{}.{}",
          platform::POWER_MANAGEMENT,
          version.get_field::<{ VERSION_MAJOR.offset }, { VERSION_MAJOR.width }>(),
          version.get_field::<{ VERSION_MINOR.offset }, { VERSION_MINOR.width }>()
        ),
        Err(result) => println!(
          "Power management: {} (version unavailable, PSCI_VERSION returned {result})",
          platform::POWER_MANAGEMENT
        ),
      }
    }
  }
}

fn print_heap_stats() {
  let stats = heap::stats();

  println!("Kernel heap");
  for (label, bytes) in [
    ("Capacity", stats.capacity),
    ("Allocated", stats.allocated_bytes),
    ("Available", stats.free_bytes),
    ("Largest free block", stats.largest_free_block),
  ] {
    println!("  {label:<24}{}", ByteSize(bytes as u64));
  }
  println!("  {:<24}{}", "Free blocks", stats.free_blocks);
  if stats.free_bytes == 0 {
    println!("  External fragmentation undefined (no free memory)");
  } else {
    let fragmented = stats.free_bytes - stats.largest_free_block;
    let tenths = fragmented as u128 * 1_000 / stats.free_bytes as u128;
    println!("  External fragmentation {}.{}%", tenths / 10, tenths % 10);
  }
}

fn exercise_heap() -> Result<(), &'static str> {
  let cases = [(128, 0x5a_u8), (512, 0xa5), (256, 0x3c)];
  let mut buffers = [Vec::new(), Vec::new(), Vec::new()];
  for (buffer, (size, pattern)) in buffers.iter_mut().zip(cases) {
    buffer
      .try_reserve_exact(size)
      .map_err(|_| "could not allocate test buffers")?;
    buffer.resize(size, pattern);
  }

  for (buffer, (_, pattern)) in buffers.iter().zip(cases) {
    if black_box(buffer.as_slice())
      .iter()
      .any(|&byte| byte != pattern)
    {
      return Err("test buffer contents changed");
    }
  }
  Ok(())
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
