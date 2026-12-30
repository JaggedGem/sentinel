//! Memory management unit (MMU) translation geometry. Virtual addresses (VA) and physical
//! addresses (PA) each use a 32-bit window in this kernel.
//!
//! References
//! - [Arm Memory management §7, translation granules and block sizes](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=18)
//! - [Address bounds](address.rs#L31)

pub mod address;
pub mod descriptor;
pub mod table;

pub const VA_BITS: u32 = 32;
pub const VA_SPACE_SIZE: u64 = 1u64 << VA_BITS;
pub const VA_MAX: u64 = VA_SPACE_SIZE - 1;

pub const PA_BITS: u32 = 32;
pub const PA_SPACE_SIZE: u64 = 1u64 << PA_BITS;
