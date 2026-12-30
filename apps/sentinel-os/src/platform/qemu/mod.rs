//! Device addresses for the QEMU virt machine. The emulated serial controller needs no pin
//! multiplexing.
//!
//! References
//! - [QEMU base memory map](https://github.com/qemu/qemu/blob/v9.2.0/hw/arm/virt.c#L159-L221)
//! - [Emulator arguments](../../../../../.cargo/config.toml#L15)

pub mod interrupts;
pub mod memory;
pub mod power;
pub mod watchdog;

pub const NAME: &str = "QEMU virt";
pub const INTERRUPT_CONTROLLER: &str = "GICv2";
pub const POWER_MANAGEMENT: &str = "PSCI";

pub use sentinel_layout::QEMU_RAM_BASE as RAM_BASE;
pub const UART_BASE: usize = 0x0900_0000;
pub const UART_CLOCK_HZ: u32 = 24_000_000;

pub fn init_uart_pins() {}
