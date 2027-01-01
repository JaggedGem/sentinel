//! Physical MMIO base addresses for Raspberry Pi 3.

pub const PERIPHERAL_BASE: usize = 0x3F00_0000;

pub const SYSTEM_TIMER_BASE: usize = PERIPHERAL_BASE + 0x0000_3000;
pub const IRQ_BASE: usize = PERIPHERAL_BASE + 0x0000_B000;
pub const MAILBOX_BASE: usize = PERIPHERAL_BASE + 0x0000_B880;
pub const PM_BASE: usize = PERIPHERAL_BASE + 0x0010_0000;
pub const GPIO_BASE: usize = PERIPHERAL_BASE + 0x0020_0000;
pub const UART_BASE: usize = PERIPHERAL_BASE + 0x0020_1000;

pub const LOCAL_BASE: usize = 0x4000_0000;
