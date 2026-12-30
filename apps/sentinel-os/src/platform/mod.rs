//! Expose one board implementation to the kernel. The build script selects the matching
//! linker layout.
//!
//! References
//! - [Board feature selection](../../build.rs#L13)

#[cfg(all(feature = "qemu-virt", feature = "rpi3"))]
compile_error!("Select exactly one platform");

#[cfg(not(any(feature = "qemu-virt", feature = "rpi3")))]
compile_error!("No platform selected");

#[cfg(feature = "qemu-virt")]
mod qemu;

#[cfg(feature = "qemu-virt")]
pub use qemu::*;

#[cfg(feature = "rpi3")]
mod rpi3;

#[cfg(feature = "rpi3")]
pub use rpi3::*;
