#![expect(dead_code, reason = "will be used by the pmm")]

use sentinel_bitops::{BitOps, field_mask};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitmapError {
  InsufficientStorage,
  IndexOutOfBounds,
  InvalidRange,
}

pub struct Bitmap<'a> {
  words: &'a mut [u64],
  bit_count: usize,
}

impl<'a> Bitmap<'a> {
  pub const fn required_words(bit_count: usize) -> usize {
    bit_count.div_ceil(64)
  }

  pub fn new(words: &'a mut [u64], bit_count: usize) -> Result<Self, BitmapError> {
    let required = Self::required_words(bit_count);

    if words.len() < required {
      return Err(BitmapError::InsufficientStorage);
    }

    Ok(Self {
      words: &mut words[..required],
      bit_count,
    })
  }

  pub fn fill(&mut self, value: bool) {
    self.words.fill(if value { u64::MAX } else { 0 });
  }

  pub fn len(&self) -> usize {
    self.bit_count
  }

  // Individual operations
  /// Tries to get the position of a bit inside the bitmap.
  /// It will return the Ok variant if the index is within bounds.
  /// Inside the Ok variant is a tuple where (word_index, bit_index)
  /// where the bit_index is the index of the bit in the word_index word
  fn get_pos(&self, index: usize) -> Result<(usize, u32), BitmapError> {
    if index >= self.bit_count {
      return Err(BitmapError::IndexOutOfBounds);
    }

    Ok((index / 64, (index % 64) as u32))
  }

  pub fn get(&self, index: usize) -> Result<bool, BitmapError> {
    let (word_index, bit_index) = self.get_pos(index)?;
    Ok(self.words[word_index].get_bit_at(bit_index))
  }

  pub fn set(&mut self, index: usize) -> Result<(), BitmapError> {
    let (word_index, bit_index) = self.get_pos(index)?;
    self.words[word_index].set_bit_at(bit_index);
    Ok(())
  }

  pub fn clear(&mut self, index: usize) -> Result<(), BitmapError> {
    let (word_index, bit_index) = self.get_pos(index)?;
    self.words[word_index].clear_bit_at(bit_index);
    Ok(())
  }

  pub fn write(&mut self, index: usize, value: bool) -> Result<(), BitmapError> {
    let (word_index, bit_index) = self.get_pos(index)?;
    self.words[word_index].write_bit_at(bit_index, value);
    Ok(())
  }

  // Bulk operations
  pub fn fill_range(
    &mut self,
    range: core::ops::Range<usize>,
    value: bool,
  ) -> Result<(), BitmapError> {
    if range.is_empty() {
      return Err(BitmapError::InvalidRange);
    }

    let (first, start) = self.get_pos(range.start)?;
    let (last, end) = self.get_pos(range.end - 1)?;

    let fill = if value { u64::MAX } else { 0 };

    // Range contained within a single word.
    if first == last {
      let mask = field_mask!(u64, start, end - start + 1);
      self.words[first].write_mask(mask, fill);
      return Ok(());
    }

    // First word.
    let mask = field_mask!(u64, start, u64::BITS - start);
    self.words[first].write_mask(mask, fill);

    // Complete intermediate words.
    self.words[first + 1..last].fill(fill);

    // Last word.
    let mask = field_mask!(u64, 0, end + 1);
    self.words[last].write_mask(mask, fill);

    Ok(())
  }

  // Search operations
  pub fn find_first_set(&self) -> Option<usize> {
    for (i, word) in self.words.iter().enumerate() {
      if *word == 0 {
        continue;
      }

      let index = i * 64 + word.trailing_zeros() as usize;
      return (index < self.bit_count).then_some(index);
    }

    None
  }

  pub fn find_first_clear(&self) -> Option<usize> {
    for (i, word) in self.words.iter().enumerate() {
      if *word == u64::MAX {
        continue;
      }

      let index = i * 64 + word.trailing_ones() as usize;
      return (index < self.bit_count).then_some(index);
    }

    None
  }

  // Statistics
  pub fn count_set(&self) -> usize {
    let full_words = self.bit_count / 64;
    let remaining = (self.bit_count % 64) as u32;

    let mut count: usize = self.words[..full_words]
      .iter()
      .map(|word| word.count_ones() as usize)
      .sum();

    if remaining != 0 {
      let mask = field_mask!(u64, 0, remaining);
      count += (self.words[full_words] & mask).count_ones() as usize;
    }

    count
  }

  pub fn count_clear(&self) -> usize {
    self.bit_count - self.count_set()
  }
}
