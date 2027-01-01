use sentinel_bitops::{BitOps, field_value};
use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::{
    cpu::{
      current_el, data_sync_barrier, instruction_sync_barrier, invalidate_tlb, read_mair,
      read_mmfr0, read_sctlr, read_tcr, read_ttbr0, read_ttbr1, write_mair, write_sctlr, write_tcr,
      write_ttbr0, write_ttbr1,
    },
    cpuid::{parse_mmfr0, parse_sctlr},
    mmu::{PA_BITS, VA_BITS, attributes::MAIR_EL1_VALUE},
  },
  memory::address::{MemoryAddress, PhysAddr},
};

// used https://support.arm.com/documentation/ddi0601/2026-03/AArch64-Registers/TCR-EL1--Translation-Control-Register--EL1-?lang=en
#[expect(
  clippy::int_plus_one,
  reason = "field_value! checks the width of each one-bit TCR field"
)]
const TCR_EL1_VALUE: u64 = {
  const REGION_SIZE: u64 = 64 - VA_BITS as u64;
  let mut value = field_value!(u64, 0, 6, REGION_SIZE); // T0SZ: lower 4 GiB
  value |= field_value!(u64, 7, 1, 0); // EPD0: allow TTBR0 walks
  value |= field_value!(u64, 8, 2, 0b01); // IRGN0: inner write-back, read/write allocate
  value |= field_value!(u64, 10, 2, 0b01); // ORGN0: outer write-back, read/write allocate
  value |= field_value!(u64, 12, 2, 0b11); // SH0: inner shareable
  value |= field_value!(u64, 14, 2, 0b00); // TG0: 4 KiB granule

  value |= field_value!(u64, 16, 6, REGION_SIZE); // T1SZ: upper 4 GiB
  value |= field_value!(u64, 22, 1, 0); // A1: use the ASID from TTBR0
  value |= field_value!(u64, 23, 1, 1); // EPD1: disable TTBR1 walks
  value |= field_value!(u64, 24, 2, 0b00); // IRGN1: inner non-cacheable
  value |= field_value!(u64, 26, 2, 0b00); // ORGN1: outer non-cacheable
  value |= field_value!(u64, 28, 2, 0b00); // SH1: non-shareable
  value |= field_value!(u64, 30, 2, 0b10); // TG1: 4 KiB granule (different encoding from TG0)

  assert!(PA_BITS == 32);
  value |= field_value!(u64, 32, 3, 0b000); // IPS: 32-bit physical addresses
  value |= field_value!(u64, 36, 1, 0); // AS: 8-bit ASIDs
  value |= field_value!(u64, 37, 1, 0); // TBI0: check the lower region's top byte
  value |= field_value!(u64, 38, 1, 0); // TBI1: check the upper region's top byte
  value
};

const SCTLR_MMU_INDEX: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MMUSupportError {
  InvalidExceptionLevel(u8),
  UnsupportedASIDBits,
  UnsupportedPAWidth(u8),
  UnsupportedTranslationGranule,
  EnabledDataCache,
  EnabledInstructionCache,
  EnabledMMU,
}

pub fn check_support() -> Result<(), MMUSupportError> {
  let current_el = current_el();
  if current_el != 1 {
    return Err(MMUSupportError::InvalidExceptionLevel(current_el));
  }

  let mmfr0 = read_mmfr0();
  let memory = parse_mmfr0(mmfr0);

  if memory.asid_bits.is_none() {
    return Err(MMUSupportError::UnsupportedASIDBits);
  }

  if memory
    .physical_address_bits
    .is_none_or(|supp_pa| u32::from(supp_pa) < PA_BITS)
  {
    return Err(MMUSupportError::UnsupportedPAWidth(
      memory.physical_address_bits.unwrap_or(0),
    ));
  }

  if memory.stage1_granules[0].1.is_none_or(|gran_4k| !gran_4k) {
    return Err(MMUSupportError::UnsupportedTranslationGranule);
  }

  let sctlr = read_sctlr();
  let system = parse_sctlr(sctlr);

  if system.data_cache {
    return Err(MMUSupportError::EnabledDataCache);
  }

  if system.instruction_cache {
    return Err(MMUSupportError::EnabledInstructionCache);
  }

  if system.mmu {
    return Err(MMUSupportError::EnabledMMU);
  }

  Ok(())
}

/// Sets the memory attributes used by the kernel's page descriptors.
///
/// # Safety
///
/// Call during exclusive EL1 initialization with the MMU disabled. Page
/// descriptors must use the attribute indices defined by this MAIR layout.
pub unsafe fn config_mair() {
  unsafe { write_mair(MAIR_EL1_VALUE) };
}

/// Configures 4 KiB translation tables and disables TTBR1 walks.
///
/// # Safety
///
/// Call during exclusive EL1 initialization with the MMU disabled after
/// verifying CPU support with [`check_support`]. Synchronize the register
/// changes before using the new translation regime.
pub unsafe fn config_tcr() {
  unsafe { write_tcr(TCR_EL1_VALUE) };
}

/// Installs the kernel root table with ASID zero and clears TTBR1.
///
/// # Safety
///
/// Call during exclusive EL1 initialization with the MMU disabled and TTBR1
/// walks disabled. The address must identify a root table within the configured
/// physical address range. Initialize it before enabling translation and keep
/// it allocated while in use.
///
/// # Panics
///
/// Panics if the root table address is not page-aligned.
pub unsafe fn config_ttbr(t_table_addr: PhysAddr) {
  assert!(t_table_addr.is_aligned(PAGE_SIZE));

  // The aligned physical address leaves the ASID and control bits clear.
  unsafe {
    write_ttbr0(t_table_addr.addr());
    write_ttbr1(0);
  }
}

pub fn check_configured_registers(t_table_addr: PhysAddr) -> bool {
  read_mair() == MAIR_EL1_VALUE
    && read_tcr() == TCR_EL1_VALUE
    && read_ttbr0() == t_table_addr.addr()
    && read_ttbr1() == 0
}

/// Enables EL1 address translation.
///
/// # Safety
///
/// With interrupts masked and the MMU disabled, the caller must configure
/// valid translation tables and memory attributes. The current code, stack,
/// and live data must remain accessible at their current addresses.
pub unsafe fn enable_mmu() {
  data_sync_barrier();

  invalidate_tlb();

  data_sync_barrier();
  instruction_sync_barrier();

  let mut sctlr = read_sctlr();
  sctlr.set_bit::<SCTLR_MMU_INDEX>();

  unsafe {
    write_sctlr(sctlr);
  }

  instruction_sync_barrier();
}
