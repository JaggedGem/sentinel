#[cfg(feature = "qemu-virt")]
pub mod gic;

#[cfg(feature = "qemu-virt")]
pub mod psci;

#[cfg(feature = "rpi3")]
pub mod bcm2836_irq;

#[cfg(feature = "rpi3")]
pub mod bcm2835_irq;

#[cfg(feature = "rpi3")]
pub mod bcm2835_pm;

#[cfg(feature = "rpi3")]
pub mod bcm2835_mailbox;

pub mod uart;
