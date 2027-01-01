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
const MMFR0_ASID_BITS: BitField = BitField::new(4, 4);

const ISAR0_AES: BitField = BitField::new(4, 4);
const ISAR0_SHA2: BitField = BitField::new(12, 4);
const ISAR0_SHA1: BitField = BitField::new(8, 4);
const ISAR0_SHA3: BitField = BitField::new(32, 4);
const ISAR0_SM3: BitField = BitField::new(36, 4);
const ISAR0_SM4: BitField = BitField::new(40, 4);

const SCTLR_MMU: u32 = 0;
const SCTLR_DATA_CACHE: u32 = 2;
const SCTLR_INSTRUCTION_CACHE: u32 = 12;

const CLIDR_CACHE_LEVELS: usize = 7;
const CLIDR_CACHE_TYPE_BITS: u32 = 3;
const CLIDR_CACHE_TYPE_NONE: u64 = 0b000;
const CLIDR_CACHE_TYPE_INSTRUCTION_ONLY: u64 = 0b001;
const CLIDR_CACHE_TYPE_DATA_ONLY: u64 = 0b010;
const CLIDR_CACHE_TYPE_SEPARATE: u64 = 0b011;
const CLIDR_CACHE_TYPE_UNIFIED: u64 = 0b100;

const CCSIDR_LINE_SIZE_BITS: BitField = BitField::new(0, 3);
const CCSIDR_ASSOCIATIVITY_BITS: BitField = BitField::new(3, 10);
const CCSIDR_NUM_SETS_BITS: BitField = BitField::new(13, 15);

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
  pub asid_bits: Option<u8>,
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
  let asid_bits = match value.get_field::<{ MMFR0_ASID_BITS.offset }, { MMFR0_ASID_BITS.width }>() {
    0 => Some(8),
    2 => Some(16),
    _ => None,
  };
  MemoryFeatures {
    physical_address_bits,
    stage1_granules: [(4, granule_4k), (16, granule_16k), (64, granule_64k)],
    asid_bits,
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

pub struct SystemFeatures {
  pub mmu: bool,
  pub data_cache: bool,
  pub instruction_cache: bool,
}

pub fn parse_sctlr(value: u64) -> SystemFeatures {
  SystemFeatures {
    mmu: value.get_bit::<SCTLR_MMU>(),
    data_cache: value.get_bit::<SCTLR_DATA_CACHE>(),
    instruction_cache: value.get_bit::<SCTLR_INSTRUCTION_CACHE>(),
  }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CacheType {
  NoCache,
  InstructionOnly,
  DataOnly,
  SeparateInsAndData,
  UnifiedInsAndData,
}

/// Decode cache types from L1 through L7, preserving reserved encodings as None.
pub fn parse_clidr(mut value: u64) -> [Option<CacheType>; CLIDR_CACHE_LEVELS] {
  core::array::from_fn(|_| {
    let cache_type = value.get_field::<0, CLIDR_CACHE_TYPE_BITS>();
    value >>= CLIDR_CACHE_TYPE_BITS;
    match cache_type {
      CLIDR_CACHE_TYPE_NONE => Some(CacheType::NoCache),
      CLIDR_CACHE_TYPE_INSTRUCTION_ONLY => Some(CacheType::InstructionOnly),
      CLIDR_CACHE_TYPE_DATA_ONLY => Some(CacheType::DataOnly),
      CLIDR_CACHE_TYPE_SEPARATE => Some(CacheType::SeparateInsAndData),
      CLIDR_CACHE_TYPE_UNIFIED => Some(CacheType::UnifiedInsAndData),
      _ => None,
    }
  })
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct CacheSize {
  pub line_size: u64,
  pub associativity: u64,
  pub num_sets: u64,
}

/// Decodes the original `CCSIDR_EL1` layout. This assumes `FEAT_CCIDX` is absent
/// because the extended format changes the associativity and set count fields.
pub fn parse_ccsidr(value: u64) -> CacheSize {
  let ls_field =
    value.get_field::<{ CCSIDR_LINE_SIZE_BITS.offset }, { CCSIDR_LINE_SIZE_BITS.width }>();
  let assoc_field =
    value.get_field::<{ CCSIDR_ASSOCIATIVITY_BITS.offset }, { CCSIDR_ASSOCIATIVITY_BITS.width }>();
  let ns_field =
    value.get_field::<{ CCSIDR_NUM_SETS_BITS.offset }, { CCSIDR_NUM_SETS_BITS.width }>();

  CacheSize {
    line_size: (1 << (ls_field + 4)),
    associativity: assoc_field + 1,
    num_sets: ns_field + 1,
  }
}
