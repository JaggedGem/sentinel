// Each discriminant is both the descriptor AttrIndx and the MAIR byte index.
macro_rules! memory_types {
  ($($name:ident = $index:literal => $attr:literal),+ $(,)?) => {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum MemoryType {
      $($name = $index),+
    }

    pub(super) const MAIR_EL1_VALUE: u64 = {
      let mut value = 0u64;
      $(
        let attr: u8 = $attr;
        value |= (attr as u64) << (8 * MemoryType::$name as u64);
      )+
      value
    };
  };
}

memory_types! {
  Device = 0 => 0x00, // Device-nGnRnE
  Normal = 1 => 0xff, // Inner and outer write-back, read/write allocate
}
