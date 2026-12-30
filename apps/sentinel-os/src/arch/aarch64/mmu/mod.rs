pub mod address;
pub mod descriptor;

pub const VA_BITS: u32 = 32;
pub const VA_SPACE_SIZE: u64 = 1u64 << VA_BITS;
pub const VA_MAX: u64 = VA_SPACE_SIZE - 1;

pub const PA_BITS: u32 = 32;
pub const PA_SPACE_SIZE: u64 = 1u64 << PA_BITS;
