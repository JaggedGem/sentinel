#[cfg(feature = "qemu-virt")]
pub mod gic;

#[cfg(feature = "rpi3")]
pub mod bcm2836_irq;

pub mod uart;
