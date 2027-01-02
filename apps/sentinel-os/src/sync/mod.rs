//! Single-core synchronization for foreground code and interrupt handlers.
//!
//! References
//! - [Local interrupt masking](critical_section.rs#L14)

pub mod critical_section;
pub mod ring_buffer;
pub mod static_cell;
pub mod wait;
