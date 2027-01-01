use pretty_assertions::assert_eq;
use sentinel_bitops::{BitField, BitOps, bit_mask, field_mask, field_masks};

macro_rules! check_word {
  ($test:ident,$word:ty) => {
    #[test]
    fn $test() {
      const TOP: u32 = <$word>::BITS - 1;
      let high: $word = 1 << TOP;
      assert_eq!(bit_mask!($word, TOP), high);
      for i in 0..=TOP {
        assert_eq!(<$word>::bit_mask_at(i), 1 << i);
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
