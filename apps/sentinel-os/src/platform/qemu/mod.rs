pub mod interrupts;
pub mod memory;
pub mod power;
pub mod watchdog;

pub const NAME: &str = "QEMU virt";
pub const INTERRUPT_CONTROLLER: &str = "GICv2";
pub const POWER_MANAGEMENT: &str = "PSCI";

pub const RAM_BASE: usize = 0x4000_0000;
pub const UART_BASE: usize = 0x0900_0000;
pub const UART_CLOCK_HZ: u32 = 24_000_000;

pub fn init_uart_pins() {}
