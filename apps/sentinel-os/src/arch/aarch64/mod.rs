//! Architecture support shared by the emulated and physical boards.
//!
//! References
//! - [Kernel initialization order](../../main.rs#L51)

pub mod cache;
pub mod cpu;
pub mod cpuid;
pub mod exceptions;
pub mod mmu;
pub mod timer;
