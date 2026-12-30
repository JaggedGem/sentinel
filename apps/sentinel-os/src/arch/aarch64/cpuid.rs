//! Decode processor identification (CPUID) registers separately from reading them so the
//! decoders can run on the host.
//!
//! References
//! - [Cortex-A53 §4.3.1, main ID (MIDR_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=75)
//! - [Cortex-A53 §4.3.2, multiprocessor affinity (MPIDR_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=76)
//! - [Cortex-A53 §4.3.18, processor features (ID_AA64PFR0_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=98)
//! - [Cortex-A53 §4.3.20, instruction set attributes (ID_AA64ISAR0_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=101)
//! - [Neoverse V1 §3.2.73, later ISAR0 fields including SHA3, SM3 and SM4](https://documentation-service.arm.com/static/6333fe3fda191e7fe057d03b#page=194)
//! - [Cortex-A53 §4.3.21, memory model features (ID_AA64MMFR0_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=102)

use sentinel_bitops::{BitField, BitOps};

const MIDR_IMPLEMENTER: BitField = BitField::new(24, 8);
const MIDR_VARIANT: BitField = BitField::new(20, 4);
const MIDR_ARCHITECTURE: BitField = BitField::new(16, 4);
const MIDR_PART_NUMBER: BitField = BitField::new(4, 12);
const MIDR_REVISION: BitField = BitField::new(0, 4);
const MPIDR_AFF3: BitField = BitField::new(32, 8);
const MPIDR_AFF2: BitField = BitField::new(16, 8);
const MPIDR_AFF1: BitField = BitField::new(8, 8);
const MPIDR_AFF0: BitField = BitField::new(0, 8);
const PFR0_FP: BitField = BitField::new(16, 4);
const PFR0_ADVSIMD: BitField = BitField::new(20, 4);
pub(crate) const MMFR0_PARANGE: BitField = BitField::new(0, 4);
const MMFR0_TGRAN4: BitField = BitField::new(28, 4);
const MMFR0_TGRAN16: BitField = BitField::new(20, 4);
const MMFR0_TGRAN64: BitField = BitField::new(24, 4);
const ISAR0_AES: BitField = BitField::new(4, 4);
const ISAR0_SHA2: BitField = BitField::new(12, 4);
const ISAR0_SHA1: BitField = BitField::new(8, 4);
const ISAR0_SHA3: BitField = BitField::new(32, 4);
const ISAR0_SM3: BitField = BitField::new(36, 4);
const ISAR0_SM4: BitField = BitField::new(40, 4);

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

pub fn parse_midr(value: u64) -> MIDRMeta {
  MIDRMeta {
    implementer: value.get_field::<{ MIDR_IMPLEMENTER.offset }, { MIDR_IMPLEMENTER.width }>(),
    variant: value.get_field::<{ MIDR_VARIANT.offset }, { MIDR_VARIANT.width }>(),
    architecture: value.get_field::<{ MIDR_ARCHITECTURE.offset }, { MIDR_ARCHITECTURE.width }>(),
    part_number: value.get_field::<{ MIDR_PART_NUMBER.offset }, { MIDR_PART_NUMBER.width }>(),
    revision: value.get_field::<{ MIDR_REVISION.offset }, { MIDR_REVISION.width }>(),
  }
}

/// Affinity levels ordered from Aff3 (highest) to Aff0 (lowest).
pub fn parse_mpidr(value: u64) -> [u8; 4] {
  // The byte between Aff3 and Aff2 contains flags, not another affinity level.
  [
    value.get_field::<{ MPIDR_AFF3.offset }, { MPIDR_AFF3.width }>() as u8,
    value.get_field::<{ MPIDR_AFF2.offset }, { MPIDR_AFF2.width }>() as u8,
    value.get_field::<{ MPIDR_AFF1.offset }, { MPIDR_AFF1.width }>() as u8,
    value.get_field::<{ MPIDR_AFF0.offset }, { MPIDR_AFF0.width }>() as u8,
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

/// Report floating-point (FP) and Advanced SIMD (single instruction, multiple
/// data) support in that order. FP16 denotes half-precision arithmetic.
pub fn parse_pfr0(value: u64) -> (FpSupport, FpSupport) {
  (
    fp_support(value.get_field::<{ PFR0_FP.offset }, { PFR0_FP.width }>()),
    fp_support(value.get_field::<{ PFR0_ADVSIMD.offset }, { PFR0_ADVSIMD.width }>()),
  )
}

pub struct MemoryFeatures {
  pub physical_address_bits: Option<u8>,
  pub stage1_granules: [(u8, Option<bool>); 3],
}

/// Decode the physical address range (PARange) and translation granules
/// (TGran) in KiB. None preserves an unrecognized hardware encoding.
pub fn parse_mmfr0(value: u64) -> MemoryFeatures {
  let physical_address_bits = [32, 36, 40, 42, 44, 48, 52, 56]
    .get(value.get_field::<{ MMFR0_PARANGE.offset }, { MMFR0_PARANGE.width }>() as usize)
    .copied();
  // TGran16 encodes absence as zero. TGran4 and TGran64 use 0xf for absence.
  let granule_4k = match value.get_field::<{ MMFR0_TGRAN4.offset }, { MMFR0_TGRAN4.width }>() {
    0 | 1 => Some(true),
    0xf => Some(false),
    _ => None,
  };
  let granule_16k = match value.get_field::<{ MMFR0_TGRAN16.offset }, { MMFR0_TGRAN16.width }>() {
    0 => Some(false),
    1 | 2 => Some(true),
    _ => None,
  };
  let granule_64k = match value.get_field::<{ MMFR0_TGRAN64.offset }, { MMFR0_TGRAN64.width }>() {
    0 => Some(true),
    0xf => Some(false),
    _ => None,
  };
  MemoryFeatures {
    physical_address_bits,
    stage1_granules: [(4, granule_4k), (16, granule_16k), (64, granule_64k)],
  }
}

/// Decode instruction support. The Advanced Encryption Standard (AES) field
/// also advertises polynomial multiply (PMULL). The Secure Hash Algorithm
/// (SHA) 2 field distinguishes SHA-256 from the extension adding SHA-512.
pub fn parse_isar0_crypto(value: u64) -> [(&'static str, bool); 8] {
  let aes = value.get_field::<{ ISAR0_AES.offset }, { ISAR0_AES.width }>();
  let sha2 = value.get_field::<{ ISAR0_SHA2.offset }, { ISAR0_SHA2.width }>();
  [
    ("AES", matches!(aes, 1 | 2)),
    ("PMULL", aes == 2),
    (
      "SHA-1",
      value.get_field::<{ ISAR0_SHA1.offset }, { ISAR0_SHA1.width }>() == 1,
    ),
    ("SHA-256", matches!(sha2, 1 | 2)),
    ("SHA-512", sha2 == 2),
    (
      "SHA-3",
      value.get_field::<{ ISAR0_SHA3.offset }, { ISAR0_SHA3.width }>() == 1,
    ),
    (
      "SM3",
      value.get_field::<{ ISAR0_SM3.offset }, { ISAR0_SM3.width }>() == 1,
    ),
    (
      "SM4",
      value.get_field::<{ ISAR0_SM4.offset }, { ISAR0_SM4.width }>() == 1,
    ),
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
