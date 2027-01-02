//! Physical memory layout, reservations and page-aligned free ranges.
//!
//! References
//! - [Shared page size](../../../../crates/sentinel-layout/constants.rs#L10)
//! - [Map construction](map.rs#L66)

pub mod address;
pub mod frame;
pub mod heap;
pub mod layout;
pub mod map;
pub mod pmm;
pub mod region;

pub use sentinel_layout::PAGE_SIZE;
