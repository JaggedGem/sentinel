//! Physical MMIO base addresses for the [QEMU virt machine](https://github.com/qemu/qemu/blob/v9.2.0/hw/arm/virt.c#L159-L221).

pub const GICD_BASE: usize = 0x0800_0000;
pub const GICC_BASE: usize = 0x0801_0000;
pub const UART_BASE: usize = 0x0900_0000;
