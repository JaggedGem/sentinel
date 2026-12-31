//! Unsigned word operations for registers and descriptors. Bit zero is the least
//! significant bit.
//!
//! References
//! - [Descriptor field encoding](../../../apps/sentinel-os/src/arch/aarch64/mmu/descriptor.rs#L113)

#![no_std]

mod bit_field;

pub use bit_field::*;

/// Bit manipulation operations for unsigned integer words.
///
/// Bit indices are zero-based, starting at the least significant bit.
/// Field offsets and widths are const generics, with compile-time validation.
/// Field values are right-aligned; mask values are already positioned.
pub trait BitOps: Sized + Copy {
  // Single-bit operations
  fn get_bit<const INDEX: u32>(self) -> bool;
  fn set_bit<const INDEX: u32>(&mut self);
  fn clear_bit<const INDEX: u32>(&mut self);
  fn toggle_bit<const INDEX: u32>(&mut self);
  fn write_bit<const INDEX: u32>(&mut self, value: bool);

  // Bitfield operations
  fn get_field<const OFFSET: u32, const WIDTH: u32>(self) -> Self;
  fn set_field<const OFFSET: u32, const WIDTH: u32>(&mut self, value: Self);
  fn clear_field<const OFFSET: u32, const WIDTH: u32>(&mut self);

  // Mask operations
  /// Produces a mask for a runtime bit index. Panics if the index is out of bounds.
  fn bit_mask_at(index: u32) -> Self;
  fn get_mask(self, mask: Self) -> Self;
  fn set_mask(&mut self, mask: Self);
  fn clear_mask(&mut self, mask: Self);
  fn toggle_mask(&mut self, mask: Self);
  fn write_mask(&mut self, mask: Self, value: Self);

  // Mask queries
  fn has_any(self, mask: Self) -> bool;
  fn has_all(self, mask: Self) -> bool;
}

/// Produces a mask for one compile-time bit index.
#[macro_export]
macro_rules! bit_mask {
  ($t:ty, $index:expr) => {
    const {
      assert!($index < <$t>::BITS, "bit index out of bounds");
      (1 as $t) << $index
    }
  };
}

// Returns (right-aligned value mask, positioned field mask).
#[doc(hidden)]
#[macro_export]
macro_rules! field_masks {
  ($t:ty, $offset:expr, $width:expr) => {
    const {
      assert!($width > 0, "bitfield width must be nonzero");
      assert!($width <= <$t>::BITS, "bitfield width exceeds word size");
      assert!(
        $offset <= <$t>::BITS - $width,
        "bitfield exceeds word bounds"
      );

      let value_mask = <$t>::MAX >> (<$t>::BITS - $width);
      let positioned_mask = value_mask << $offset;

      (value_mask, positioned_mask)
    }
  };
}

/// Produces a positioned mask for a compile-time field.
#[macro_export]
macro_rules! field_mask {
  ($t:ty, $offset:expr, $width:expr) => {
    $crate::field_masks!($t, $offset, $width).1
  };
}

/// Checks and positions a constant field value for use in a register word.
#[macro_export]
macro_rules! field_value {
  ($t:ty, $offset:expr, $width:expr, $value:expr) => {
    const {
      let (value_mask, _) = $crate::field_masks!($t, $offset, $width);
      let value: $t = $value;
      assert!(value <= value_mask, "value exceeds bitfield width");
      value << $offset
    }
  };
}

macro_rules! impl_bit_ops {
  ($t:ty) => {
    impl BitOps for $t {
      #[inline]
      fn get_bit<const INDEX: u32>(self) -> bool {
        let mask = bit_mask!($t, INDEX);
        (self & mask) != 0
      }

      #[inline]
      fn set_bit<const INDEX: u32>(&mut self) {
        let mask = bit_mask!($t, INDEX);
        *self |= mask;
      }

      #[inline]
      fn clear_bit<const INDEX: u32>(&mut self) {
        let mask = bit_mask!($t, INDEX);
        *self &= !mask;
      }

      #[inline]
      fn toggle_bit<const INDEX: u32>(&mut self) {
        let mask = bit_mask!($t, INDEX);
        *self ^= mask;
      }

      #[inline]
      fn write_bit<const INDEX: u32>(&mut self, value: bool) {
        let mask = bit_mask!($t, INDEX);

        if value {
          *self |= mask;
        } else {
          *self &= !mask;
        }
      }

      #[inline]
      fn get_field<const OFFSET: u32, const WIDTH: u32>(self) -> Self {
        let (value_mask, _) = field_masks!($t, OFFSET, WIDTH);
        (self >> OFFSET) & value_mask
      }

      #[inline]
      fn set_field<const OFFSET: u32, const WIDTH: u32>(&mut self, value: Self) {
        let (value_mask, positioned_mask) = field_masks!($t, OFFSET, WIDTH);

        assert!(value <= value_mask, "value exceeds bitfield width");

        *self = (*self & !positioned_mask) | (value << OFFSET);
      }

      #[inline]
      fn clear_field<const OFFSET: u32, const WIDTH: u32>(&mut self) {
        let (_, positioned_mask) = field_masks!($t, OFFSET, WIDTH);
        *self &= !positioned_mask;
      }

      #[inline]
      fn bit_mask_at(index: u32) -> Self {
        (1 as $t)
          .checked_shl(index)
          .expect("bit index out of bounds")
      }

      #[inline]
      fn get_mask(self, mask: Self) -> Self {
        self & mask
      }

      #[inline]
      fn set_mask(&mut self, mask: Self) {
        *self |= mask;
      }

      #[inline]
      fn clear_mask(&mut self, mask: Self) {
        *self &= !mask;
      }

      #[inline]
      fn toggle_mask(&mut self, mask: Self) {
        *self ^= mask;
      }

      #[inline]
      fn write_mask(&mut self, mask: Self, value: Self) {
        *self = (*self & !mask) | (value & mask);
      }

      #[inline]
      fn has_any(self, mask: Self) -> bool {
        (self & mask) != 0
      }

      #[inline]
      fn has_all(self, mask: Self) -> bool {
        (self & mask) == mask
      }
    }
  };
}

impl_bit_ops!(u32);
impl_bit_ops!(u64);
impl_bit_ops!(usize);
