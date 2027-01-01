use core::arch::asm;

use sentinel_bitops::{BitField, BitOps};

#[cfg(feature = "rpi3")]
use crate::arch::aarch64::cpu::{read_cpuectlr, write_cpuectlr};
use crate::arch::aarch64::{
  cpu::{
    data_sync_barrier, instruction_sync_barrier, invalidate_dc, read_ccsidr, read_clidr,
    read_sctlr, write_csselr, write_sctlr,
  },
  cpuid::{CacheSize, CacheType, parse_ccsidr, parse_clidr},
};

const SCTLR_IC_INDEX: u32 = 12;
const SCTLR_DC_INDEX: u32 = 2;

const CSSELR_LVL_FIELD: BitField = BitField::new(1, 3);

const IDC_OP_CL_BITS: BitField = BitField::new(1, 3);

#[cfg(feature = "rpi3")]
const CPUECTLR_SMPEN_INDEX: u32 = 6;

#[cfg(feature = "rpi3")]
unsafe fn enable_smpen() {
  let mut val = read_cpuectlr();

  val.set_bit::<CPUECTLR_SMPEN_INDEX>();

  unsafe {
    write_cpuectlr(val);
  }

  instruction_sync_barrier();
}

#[cfg(feature = "rpi3")]
fn check_smpen() -> bool {
  read_cpuectlr().get_bit::<CPUECTLR_SMPEN_INDEX>()
}

/// Invalidates all instruction caches up to the point of unification (PoU).
///
/// # Safety
///
/// The caller must be permitted to execute `IC IALLU` and must ensure
/// any modified code is visible at the PoU before it can be refetched.
pub unsafe fn invalidate_instruction_cache() {
  data_sync_barrier();
  unsafe {
    asm!("ic iallu", options(nostack, preserves_flags));
  }
  data_sync_barrier();
  instruction_sync_barrier();
}

/// Constructs an operand to be used as input for the data cache invalidation
/// Takes as input the cache level (CL), the cache set (CS) and cache way (CW)
fn encode_set_way_operand(level: u64, set: u64, way: u64, cache_size: CacheSize) -> u64 {
  let mut op = 0u64;
  op.set_field::<{ IDC_OP_CL_BITS.offset }, { IDC_OP_CL_BITS.width }>(level);

  let a = u64::BITS - (cache_size.associativity - 1).leading_zeros();
  let l = cache_size.line_size.ilog2();

  let set_bits = set << l;
  let way_bits = way << (32 - a);

  op.set_mask(set_bits | way_bits);

  op
}

/// Invalidates the cache level (CL) provided
unsafe fn invalidate_data_cache_level(level: u64) {
  let mut val: u64 = 0u64;
  val.set_field::<{ CSSELR_LVL_FIELD.offset }, { CSSELR_LVL_FIELD.width }>(level);

  unsafe {
    write_csselr(val);
  }

  instruction_sync_barrier();

  let ccsidr = read_ccsidr();
  // Select the L1 data or unified cache again.
  unsafe {
    write_csselr(0);
  }
  instruction_sync_barrier();

  let size = parse_ccsidr(ccsidr);

  for set in 0..size.num_sets {
    for way in 0..size.associativity {
      let idc_op = encode_set_way_operand(level, set, way, size);
      unsafe {
        invalidate_dc(idc_op);
      }
    }
  }
}

/// Enables the Instruction Cache (IC)
unsafe fn enable_instruction_cache() {
  unsafe {
    invalidate_instruction_cache();
  }
  let mut sctlr = read_sctlr();
  sctlr.set_bit::<SCTLR_IC_INDEX>();

  unsafe {
    write_sctlr(sctlr);
  }

  instruction_sync_barrier();
}

/// Enables the Data Cache (DC) although the name "Cache" is more common
/// in documentation
unsafe fn enable_data_cache() {
  data_sync_barrier();

  let clidr = read_clidr();
  let types = parse_clidr(clidr);

  for (level, ctype) in types.iter().enumerate() {
    match ctype {
      Some(CacheType::NoCache) => break,

      Some(CacheType::InstructionOnly) => continue,

      Some(CacheType::DataOnly | CacheType::SeparateInsAndData | CacheType::UnifiedInsAndData) => unsafe {
        invalidate_data_cache_level(level as u64);
      },

      None => panic!("Unsupported cache type"),
    }
  }

  data_sync_barrier();

  let mut sctlr = read_sctlr();
  sctlr.set_bit::<SCTLR_DC_INDEX>();

  unsafe {
    write_sctlr(sctlr);
  }

  instruction_sync_barrier();
}

/// Initializes and enables the CPU caches.
///
/// # Safety
///
/// Must be called exclusively by the boot core with
/// interrupts disabled, the MMU enabled, and both caches
/// disabled. The cache hierarchy must contain no dirty
/// data that needs to be preserved.
///
/// # Panics
///
/// Panics on the RPI3 if the attempt to set the SMPEN bit fails
pub unsafe fn init() {
  unsafe {
    #[cfg(feature = "rpi3")]
    {
      if !check_smpen() {
        enable_smpen();

        if !check_smpen() {
          panic!("SMPEN must be set");
        }
      }
    }

    enable_instruction_cache();
    enable_data_cache();
  }
}
