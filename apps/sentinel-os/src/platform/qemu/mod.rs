pub mod interrupts;

pub const NAME: &str = "QEMU virt";

pub const RAM_BASE: usize = 0x4000_0000;
pub const UART_BASE: usize = 0x0900_0000;
pub const UART_CLOCK_HZ: u32 = 24_000_000;

pub fn init_uart_pins() {}
