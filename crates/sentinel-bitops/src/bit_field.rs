//! A field spans width consecutive bits starting at offset. BitOps validates the bounds
//! against the destination word when instantiated.
//!
//! References
//! - [Compile-time mask checks](lib.rs#L59)

pub struct BitField {
  pub offset: u32,
  pub width: u32,
}

impl BitField {
  pub const fn new(offset: u32, width: u32) -> Self {
    Self { offset, width }
  }
}
