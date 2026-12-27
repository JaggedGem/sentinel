pub struct MIDRMeta {
  pub implementer: u64,
  pub variant: u64,
  pub architecture: u64,
  pub part_number: u64,
  pub revision: u64,
}

impl MIDRMeta {
  pub const fn implementer_name(&self) -> &'static str {
    match self.implementer {
      0x41 => "ARM",
      0x42 => "Broadcom",
      0x43 => "Cavium",
      0x44 => "Digital Equipment",
      0x46 => "Fujitsu",
      0x48 => "HiSilicon",
      0x49 => "Infineon",
      0x4D => "Motorola",
      0x4E => "NVIDIA",
      0x50 => "Applied Micro",
      0x51 => "Qualcomm",
      0x56 => "Marvell",
      0x61 => "Apple",
      0x69 => "Intel",
      0x6D => "Microsoft",
      0xC0 => "Ampere",
      _ => "Unknown",
    }
  }

  pub const fn processor_name(&self) -> &'static str {
    match (self.implementer, self.part_number) {
      (0x41, 0xD03) => "Cortex-A53",
      (0x41, 0xD04) => "Cortex-A35",
      (0x41, 0xD05) => "Cortex-A55",
      (0x41, 0xD07) => "Cortex-A57",
      (0x41, 0xD08) => "Cortex-A72",
      (0x41, 0xD09) => "Cortex-A73",
      (0x41, 0xD0A) => "Cortex-A75",
      (0x41, 0xD0B) => "Cortex-A76",
      (0x41, 0xD0C) => "Neoverse N1",
      (0x41, 0xD0D) => "Cortex-A77",
      (0x41, 0xD0E) => "Cortex-A76AE",
      (0x41, 0xD40) => "Neoverse V1",
      (0x41, 0xD41) => "Cortex-A78",
      (0x41, 0xD42) => "Cortex-A78AE",
      (0x41, 0xD44) => "Cortex-X1",
      (0x41, 0xD46) => "Cortex-A510",
      (0x41, 0xD47) => "Cortex-A710",
      (0x41, 0xD80) => "Cortex-A520",
      _ => "Unknown",
    }
  }

  pub const fn architecture_name(&self) -> &'static str {
    match self.architecture {
      0xF => "CPUID scheme",
      _ => "Unknown or reserved",
    }
  }
}

/// Extracts bits n through m (inclusive),
/// using zero-based numbering from the least significant bit.
const fn get_bits(val: u64, n: u32, m: u32) -> u64 {
  let width = m - n + 1;
  // Handle full 64-bit extraction without shift overflow
  let mask = if width == 64 {
    u64::MAX
  } else {
    (1u64 << width) - 1
  };
  (val >> n) & mask
}

pub fn parse_midr(value: u64) -> MIDRMeta {
  MIDRMeta {
    implementer: get_bits(value, 24, 31),
    variant: get_bits(value, 20, 23),
    architecture: get_bits(value, 16, 19),
    part_number: get_bits(value, 4, 15),
    revision: get_bits(value, 0, 3),
  }
}

/// Affinity levels ordered from Aff3 (highest) to Aff0 (lowest).
pub fn parse_mpidr(value: u64) -> [u8; 4] {
  // The byte between Aff3 and Aff2 contains flags, not another affinity level.
  [
    get_bits(value, 32, 39) as u8,
    get_bits(value, 16, 23) as u8,
    get_bits(value, 8, 15) as u8,
    get_bits(value, 0, 7) as u8,
  ]
}

#[derive(Debug, PartialEq, Eq)]
pub enum FpSupport {
  Absent,
  Present,
  FullFp16,
  Reserved(u64),
}

fn fp_support(field: u64) -> FpSupport {
  match field {
    0 => FpSupport::Present,
    1 => FpSupport::FullFp16,
    0xf => FpSupport::Absent,
    other => FpSupport::Reserved(other),
  }
}

pub fn parse_pfr0(value: u64) -> (FpSupport, FpSupport) {
  (
    fp_support(get_bits(value, 16, 19)),
    fp_support(get_bits(value, 20, 23)),
  )
}

pub struct MemoryFeatures {
  pub physical_address_bits: Option<u8>,
  pub stage1_granules: [(u8, Option<bool>); 3],
}

pub fn parse_mmfr0(value: u64) -> MemoryFeatures {
  let physical_address_bits = [32, 36, 40, 42, 44, 48, 52, 56]
    .get(get_bits(value, 0, 3) as usize)
    .copied();
  // TGran16 encodes absence as zero. TGran4 and TGran64 use 0xf for absence.
  let granule_4k = match get_bits(value, 28, 31) {
    0 | 1 => Some(true),
    0xf => Some(false),
    _ => None,
  };
  let granule_16k = match get_bits(value, 20, 23) {
    0 => Some(false),
    1 | 2 => Some(true),
    _ => None,
  };
  let granule_64k = match get_bits(value, 24, 27) {
    0 => Some(true),
    0xf => Some(false),
    _ => None,
  };
  MemoryFeatures {
    physical_address_bits,
    stage1_granules: [(4, granule_4k), (16, granule_16k), (64, granule_64k)],
  }
}

pub fn parse_isar0_crypto(value: u64) -> [(&'static str, bool); 8] {
  let aes = get_bits(value, 4, 7);
  let sha2 = get_bits(value, 12, 15);
  [
    ("AES", matches!(aes, 1 | 2)),
    ("PMULL", aes == 2),
    ("SHA-1", get_bits(value, 8, 11) == 1),
    ("SHA-256", matches!(sha2, 1 | 2)),
    ("SHA-512", sha2 == 2),
    ("SHA-3", get_bits(value, 32, 35) == 1),
    ("SM3", get_bits(value, 36, 39) == 1),
    ("SM4", get_bits(value, 40, 43) == 1),
  ]
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn decodes_cortex_a53_midr() {
    let midr = parse_midr(0x410f_d034);
    assert_eq!(midr.implementer, 0x41);
    assert_eq!(midr.processor_name(), "Cortex-A53");
    assert_eq!(midr.part_number, 0xd03);
    assert_eq!((midr.variant, midr.revision), (0, 4));
    assert_eq!(midr.architecture, 0xf);
  }

  #[test]
  fn skips_flags_when_decoding_affinity() {
    assert_eq!(parse_mpidr(0x12_c134_5678), [0x12, 0x34, 0x56, 0x78]);
  }

  #[test]
  fn decodes_fp_and_simd_levels() {
    assert_eq!(parse_pfr0(0), (FpSupport::Present, FpSupport::Present));
    assert_eq!(
      parse_pfr0(0x1f_0000),
      (FpSupport::Absent, FpSupport::FullFp16)
    );
    assert_eq!(
      parse_pfr0(0x22_0000),
      (FpSupport::Reserved(2), FpSupport::Reserved(2))
    );
  }

  #[test]
  fn distinguishes_granule_encodings_and_reserved_values() {
    let cortex_a53 = parse_mmfr0(2);
    assert_eq!(cortex_a53.physical_address_bits, Some(40));
    assert_eq!(
      cortex_a53.stage1_granules,
      [(4, Some(true)), (16, Some(false)), (64, Some(true))]
    );

    let lpa2 = parse_mmfr0(0x1f20_0006);
    assert_eq!(lpa2.physical_address_bits, Some(52));
    assert_eq!(
      lpa2.stage1_granules,
      [(4, Some(true)), (16, Some(true)), (64, Some(false))]
    );
    assert_eq!(parse_mmfr0(0x2300_000f).physical_address_bits, None);
    assert_eq!(parse_mmfr0(0x2300_000f).stage1_granules[0], (4, None));
  }

  #[test]
  fn decodes_base_and_extended_crypto() {
    let base = parse_isar0_crypto(0x1110);
    assert_eq!(
      base.map(|(_, supported)| supported),
      [true, false, true, true, false, false, false, false]
    );
    assert!(
      parse_isar0_crypto(0x111_0000_2120)
        .iter()
        .all(|(_, supported)| *supported)
    );
    assert!(
      parse_isar0_crypto(u64::MAX)
        .iter()
        .all(|(_, supported)| !supported)
    );
  }
}
