#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationLevel {
  L1,
  L2,
  L3,
}

impl TranslationLevel {
  pub const fn from_raw(value: u8) -> Option<Self> {
    match value {
      1 => Some(Self::L1),
      2 => Some(Self::L2),
      3 => Some(Self::L3),
      _ => None,
    }
  }
}
