use pretty_assertions::assert_eq;
use sentinel_bitops::{BitField, BitOps, bit_mask, field_mask, field_masks, field_value};

macro_rules! check_word {
  ($test:ident,$word:ty) => {
    #[test]
    fn $test() {
      const TOP: u32 = <$word>::BITS - 1;
      let high: $word = 1 << TOP;
      assert_eq!(bit_mask!($word, TOP), high);
      for i in 0..=TOP {
        assert_eq!(<$word>::bit_mask_at(i), 1 << i);
        let mut bits: $word = 0;
        bits.set_bit_at(i);
        assert!(bits.get_bit_at(i));
        bits.toggle_bit_at(i);
        assert_eq!(bits, 0);
        bits.write_bit_at(i, true);
        bits.clear_bit_at(i);
        assert_eq!(bits, 0);
        bits.write_bit_at(i, false);
        assert_eq!(bits, 0);
        let width = <$word>::BITS - i;
        let mask = <$word>::MAX << i;
        assert_eq!(<$word>::field_mask_at(i, width), mask);
        assert_eq!(<$word>::field_value_at(i, width, 1), 1 << i);
        bits = <$word>::MAX;
        bits.set_field_at(i, width, 1);
        assert_eq!(bits, !mask | (1 << i));
        assert_eq!(bits.get_field_at(i, width), 1);
        bits.clear_field_at(i, width);
        assert_eq!(bits, !mask);
      }
      let mut word: $word = 1;
      word.set_bit::<TOP>();
      assert!(word.get_bit::<TOP>());
      word.toggle_bit::<0>();
      assert_eq!(word, high);
      word.clear_bit::<TOP>();
      assert_eq!(word, 0);
      word.write_bit::<0>(true);
      assert_eq!(word, 1);
      word.write_bit::<0>(false);
      assert_eq!(word, 0);

      const FIELD: BitField = BitField::new(4, 3);
      assert_eq!(field_masks!($word, FIELD.offset, FIELD.width), (7, 0x70));
      assert_eq!(field_mask!($word, 0, <$word>::BITS), <$word>::MAX);
      word.set_field::<0, { <$word>::BITS }>(<$word>::MAX);
      word.set_field::<4, 3>(5);
      assert_eq!(word.get_field::<4, 3>(), 5);
      assert_eq!(word, !0x20);
      word.clear_field::<4, 3>();
      assert_eq!(word, !0x70);

      word = 0b1010;
      assert_eq!(word.get_mask(0b0110), 2);
      assert!(word.has_any(6) && !word.has_all(6));
      assert!(!word.has_any(0) && word.has_all(0));
      word.set_mask(5);
      assert!(word.has_all(15));
      word.clear_mask(3);
      assert_eq!(word, 12);
      word.toggle_mask(6);
      assert_eq!(word, 10);
      word.write_mask(6, 0b1101);
      assert_eq!(word, 12);
    }
  };
}
check_word!(word32, u32);
check_word!(word64, u64);
check_word!(pointer_word, usize);

#[test]
#[should_panic(expected = "bit index out of bounds")]
fn rejects_first_invalid_bit() {
  u32::bit_mask_at(32);
}

#[test]
#[should_panic(expected = "value exceeds bitfield width")]
fn rejects_truncation() {
  0u64.set_field::<60, 4>(16);
}

#[test]
fn invalid_runtime_writes_leave_word_unchanged() {
  for (offset, width, value) in [
    (0, 0, 0),
    (0, 33, 0),
    (u32::MAX, 2, 0),
    (31, 2, 0),
    (4, 3, 8),
  ] {
    let mut word = 0x55u32;
    assert!(
      std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        word.set_field_at(offset, width, value);
      }))
      .is_err()
    );
    assert_eq!(word, 0x55);
  }
}

#[test]
fn macros_accept_constants_and_evaluate_runtime_arguments_once() {
  const BIT: u32 = bit_mask!(u32, 4);
  const MASKS: (u32, u32) = field_masks!(u32, 4, 3);
  const MASK: u32 = field_mask!(u32, 4, 3);
  const VALUE: u32 = field_value!(u32, 4, 3, 5);
  let mut args = [4, 4, 3, 4, 3, 4, 3, 5].into_iter();
  let mut next = || args.next().unwrap();
  assert_eq!(bit_mask!(u32, next()), BIT);
  assert_eq!(field_masks!(u32, next(), next()), MASKS);
  assert_eq!(field_mask!(u32, next(), next()), MASK);
  assert_eq!(field_value!(u32, next(), next(), next()), VALUE);
  assert_eq!(args.next(), None);
}

#[test]
#[should_panic(expected = "value exceeds bitfield width")]
fn runtime_macro_rejects_truncation() {
  let value = std::hint::black_box(8);
  let _ = field_value!(u32, 4, 3, value);
}
