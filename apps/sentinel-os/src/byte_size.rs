use core::fmt;

pub struct ByteSize(pub u64);

impl fmt::Display for ByteSize {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];

    let unit_index = self.0.checked_ilog2().unwrap_or(0) / 10;
    let unit = UNITS[unit_index as usize];
    let divisor = 1_u64 << (unit_index * 10);
    let whole = self.0 / divisor;
    let hundredths = u128::from(self.0 % divisor) * 100 / u128::from(divisor);

    if hundredths == 0 {
      write!(f, "{whole} {unit}")
    } else {
      write!(f, "{whole}.{hundredths:02} {unit}")
    }
  }
}
