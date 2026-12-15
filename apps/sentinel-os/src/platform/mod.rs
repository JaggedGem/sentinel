#[cfg(all(feature = "qemu-virt", feature = "rpi3"))]
compile_error!("Select exactly one platform");

#[cfg(not(any(feature = "qemu-virt", feature = "rpi3")))]
compile_error!("No platform selected");

#[cfg(feature = "qemu-virt")]
mod qemu_virt;

#[cfg(feature = "rpi3")]
mod rpi3;

#[cfg(feature = "qemu-virt")]
pub use qemu_virt::*;

#[cfg(feature = "rpi3")]
pub use rpi3::*;
