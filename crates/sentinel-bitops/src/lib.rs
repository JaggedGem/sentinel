//! Unsigned word operations for registers and descriptors. Bit zero is the least
//! significant bit. Mask and field macros accept both constant and runtime
//! expressions. Invalid inputs fail compilation in constant contexts and
//! panic at runtime otherwise.
//!
//! References
//! - [Descriptor field encoding](../../../apps/sentinel-os/src/arch/aarch64/mmu/descriptor.rs#L113)

#![no_std]

mod bit_field;

pub use bit_field::*;

/// Bit manipulation operations for unsigned integer words.
///
/// Bit indices are zero-based, starting at the least significant bit.
/// Const generics validate positions at compile time. Methods ending in
/// `_at` accept runtime positions and panic on invalid indices, empty fields,
/// or fields extending beyond the word. Field writes and encodings panic
/// if the value does not fit.
///
/// ```
/// use sentinel_bitops::BitOps;
/// let mut word = 0u32;
/// for slot in 0..4 {
///   word.set_field_at(slot * 4, 4, slot);
/// }
/// assert_eq!(word, 0x3210);
/// assert!(word.get_bit_at(9));
/// ```
///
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

  // Runtime positions
  #[inline]
  fn get_bit_at(self, index: u32) -> bool {
    self.has_any(Self::bit_mask_at(index))
  }

  #[inline]
  fn set_bit_at(&mut self, index: u32) {
    self.set_mask(Self::bit_mask_at(index));
  }

  #[inline]
  fn clear_bit_at(&mut self, index: u32) {
    self.clear_mask(Self::bit_mask_at(index));
  }

  #[inline]
  fn toggle_bit_at(&mut self, index: u32) {
    self.toggle_mask(Self::bit_mask_at(index));
  }

  #[inline]
  fn write_bit_at(&mut self, index: u32, value: bool) {
    if value {
      self.set_bit_at(index);
    } else {
      self.clear_bit_at(index);
    }
  }

  fn get_field_at(self, offset: u32, width: u32) -> Self;
  fn set_field_at(&mut self, offset: u32, width: u32, value: Self);

  #[inline]
  fn clear_field_at(&mut self, offset: u32, width: u32) {
    self.clear_mask(Self::field_mask_at(offset, width));
  }

  /// Returns the positioned mask for a runtime field.
  fn field_mask_at(offset: u32, width: u32) -> Self;
  /// Positions a right-aligned value for use with `write_mask`.
  fn field_value_at(offset: u32, width: u32, value: Self) -> Self;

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

/// Produces a mask for one bit index.
#[macro_export]
macro_rules! bit_mask {
  ($t:ty, $index:expr) => {{
    let index: u32 = $index;
    assert!(index < <$t>::BITS, "bit index out of bounds");
    (1 as $t) << index
  }};
}

/// Returns the right-aligned value mask and the positioned field mask.
#[macro_export]
macro_rules! field_masks {
  ($t:ty, $offset:expr, $width:expr) => {{
    let offset: u32 = $offset;
    let width: u32 = $width;
    assert!(width > 0, "bitfield width must be nonzero");
    assert!(width <= <$t>::BITS, "bitfield width exceeds word size");
    assert!(offset <= <$t>::BITS - width, "bitfield exceeds word bounds");

    let value_mask = <$t>::MAX >> (<$t>::BITS - width);
    (value_mask, value_mask << offset)
  }};
}

/// Produces a positioned mask for a field.
#[macro_export]
macro_rules! field_mask {
  ($t:ty, $offset:expr, $width:expr) => {
    $crate::field_masks!($t, $offset, $width).1
  };
}

/// Checks and positions a field value for use in a register word.
#[macro_export]
macro_rules! field_value {
  ($t:ty, $offset:expr, $width:expr, $value:expr) => {{
    let offset: u32 = $offset;
    let (value_mask, _) = $crate::field_masks!($t, offset, $width);
    let value: $t = $value;
    assert!(value <= value_mask, "value exceeds bitfield width");
    value << offset
  }};
}

macro_rules! impl_bit_ops {
  ($t:ty) => {
    impl BitOps for $t {
      #[inline]
      fn get_bit<const INDEX: u32>(self) -> bool {
        let mask = const { bit_mask!($t, INDEX) };
        (self & mask) != 0
      }

      #[inline]
      fn set_bit<const INDEX: u32>(&mut self) {
        let mask = const { bit_mask!($t, INDEX) };
        *self |= mask;
      }

      #[inline]
      fn clear_bit<const INDEX: u32>(&mut self) {
        let mask = const { bit_mask!($t, INDEX) };
        *self &= !mask;
      }

      #[inline]
      fn toggle_bit<const INDEX: u32>(&mut self) {
        let mask = const { bit_mask!($t, INDEX) };
        *self ^= mask;
      }

      #[inline]
      fn write_bit<const INDEX: u32>(&mut self, value: bool) {
        let mask = const { bit_mask!($t, INDEX) };

        if value {
          *self |= mask;
        } else {
          *self &= !mask;
        }
      }

      #[inline]
      fn get_field<const OFFSET: u32, const WIDTH: u32>(self) -> Self {
        let (value_mask, _) = const { field_masks!($t, OFFSET, WIDTH) };
        (self >> OFFSET) & value_mask
      }

      #[inline]
      fn set_field<const OFFSET: u32, const WIDTH: u32>(&mut self, value: Self) {
        let (value_mask, positioned_mask) = const { field_masks!($t, OFFSET, WIDTH) };

        assert!(value <= value_mask, "value exceeds bitfield width");

        *self = (*self & !positioned_mask) | (value << OFFSET);
      }

      #[inline]
      fn clear_field<const OFFSET: u32, const WIDTH: u32>(&mut self) {
        let (_, positioned_mask) = const { field_masks!($t, OFFSET, WIDTH) };
        *self &= !positioned_mask;
      }

      #[inline]
      fn field_mask_at(offset: u32, width: u32) -> Self {
        field_masks!($t, offset, width).1
      }

      #[inline]
      fn field_value_at(offset: u32, width: u32, value: Self) -> Self {
        field_value!($t, offset, width, value)
      }

      #[inline]
      fn get_field_at(self, offset: u32, width: u32) -> Self {
        self.get_mask(Self::field_mask_at(offset, width)) >> offset
      }

      #[inline]
      fn set_field_at(&mut self, offset: u32, width: u32, value: Self) {
        let (value_mask, mask) = field_masks!($t, offset, width);
        assert!(value <= value_mask, "value exceeds bitfield width");
        self.write_mask(mask, value << offset);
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
