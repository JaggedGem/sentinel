pub struct BitField {
  pub offset: u32,
  pub width: u32,
}

impl BitField {
  pub const fn new(offset: u32, width: u32) -> Self {
    Self { offset, width }
  }
}
