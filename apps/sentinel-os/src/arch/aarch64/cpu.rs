//! Read the current exception level (EL) and control local processor state. The data synchronization
//! barrier (DSB) completes prior accesses. WFI waits for an interrupt and WFE waits for an event.
//!
//! References
//! - [Cortex-A53 §4.3.30, system control and data cache enable (SCTLR_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=111)
//! - [WFE - Wait For Event](https://support.arm.com/documentation/ddi0597/2026-09/Base-Instructions/WFE--Wait-For-Event-)
//! - [DSB - Data Synchronization Barrier](https://support.arm.com/documentation/ddi0597/2026-09/Base-Instructions/DSB--Data-Synchronization-Barrier-)
//! - [WFI - Wait For Interrupt](https://support.arm.com/documentation/ddi0597/2026-09/Base-Instructions/WFI--Wait-For-Interrupt-)

use sentinel_bitops::{BitField, BitOps};

use core::arch::asm;

const CURRENT_EL: BitField = BitField::new(2, 2);
#[cfg(feature = "rpi3")]
const SCTLR_DATA_CACHE_INDEX: u32 = 2;

pub fn current_el() -> u8 {
  let value: u64;

  unsafe {
    asm!(
        "mrs {value}, CurrentEL",
        value = out(reg) value,
        options(nomem, nostack, preserves_flags)
    );
  }

  value.get_field::<{ CURRENT_EL.offset }, { CURRENT_EL.width }>() as u8
}

pub fn halt() -> ! {
  mask_exceptions();

  loop {
    unsafe {
      asm!("wfe", options(nomem, nostack, preserves_flags));
    }
  }
}

pub fn trigger_breakpoint() {
  unsafe {
    asm!("brk #0", options(nomem, nostack, preserves_flags));
  }
}

// The last page of the 32-bit VA space is unmapped on both boards.
// Use instructions directly so Rust never dereferences an invalid pointer.
const UNMAPPED_PAGE: usize = 0xffff_f000;

pub fn fault_read() {
  unsafe { asm!("ldr xzr, [{addr}]", addr = in(reg) UNMAPPED_PAGE, options(nostack)) }
}

pub fn fault_write() {
  unsafe { asm!("str xzr, [{addr}]", addr = in(reg) UNMAPPED_PAGE, options(nostack)) }
}

pub fn fault_execute() {
  unsafe { asm!("br {addr}", addr = in(reg) UNMAPPED_PAGE, options(noreturn)) }
}

pub fn fault_execute_never() -> Result<(), &'static str> {
  use crate::memory::{
    address::{MemoryAddress, PhysAddr},
    layout::KernelLayout,
  };

  // A nonzero mutable u32 places a naturally aligned RET in .data.
  static mut RET: u32 = 0xd65f_03c0;
  let target = &raw const RET;
  // The MMU identity maps the linker writable region as RW, PXN and UXN.
  let writable = KernelLayout::from_linker().writable();
  if !writable.contains(PhysAddr::new(target.addr() as u64)) {
    return Err("Execute-never test target is outside writable kernel memory");
  }

  // BLR writes x30. Allow a normal call return if execute protection fails.
  unsafe {
    asm!("blr {target}", target = in(reg) target, clobber_abi("C"));
  }
  Err("Memory protection validation failed: writable data executed and returned")
}

pub fn fault_permission() {
  // Attempt to store the original instruction back into the RX mapping.
  unsafe {
    asm!(
      "ldr {word:w}, [{addr}]",
      "str {word:w}, [{addr}]",
      word = out(reg) _,
      addr = in(reg) trigger_breakpoint as *const (),
      options(nostack)
    )
  }
}

pub fn fault_alignment() {
  // Exclusive loads require natural alignment even with SCTLR_EL1.A clear.
  let words = [0u64; 2];
  unsafe { asm!("ldxr xzr, [{addr}]", addr = in(reg) words.as_ptr().byte_add(1), options(nostack)) }
}

pub fn fault_out_of_range() {
  unsafe { asm!("ldr xzr, [{addr}]", addr = in(reg) 1usize << 32, options(nostack)) }
}

pub fn mask_exceptions() {
  unsafe {
    asm!(
      "msr DAIFSet, #0xf",
      options(nomem, nostack, preserves_flags)
    );
  }
}

#[inline]
pub fn data_sync_barrier() {
  unsafe {
    asm!("dsb sy", options(nostack, preserves_flags));
  }
}

#[inline]
pub fn instruction_sync_barrier() {
  unsafe {
    asm!("isb sy", options(nostack, preserves_flags));
  }
}

#[inline]
pub fn wait_for_interrupt() {
  unsafe {
    asm!("dsb sy", "wfi", options(nostack, preserves_flags));
  }
}

/// Invalidates all applicable stage-1 translations for the current VMID
/// inside the Translation Lookaside Buffer (TLB), across ASIDs for the EL1/EL0 translation regime
#[inline]
pub fn invalidate_tlb() {
  unsafe {
    asm!("tlbi vmalle1", options(nostack, preserves_flags));
  }
}

/// Invalidates a data or unified cache line by set and way.
///
/// # Safety
///
/// The operand must identify a valid cache level, set and way.
/// The cache line must not contain dirty data that needs
/// to be preserved.
#[inline]
pub unsafe fn invalidate_dc(operand: u64) {
  unsafe {
    asm!(
      "dc isw, {value}",
      value = in(reg) operand,
      options(nostack, preserves_flags)
    );
  }
}
// MRS reads a system register. The register name is part of the instruction,
// so each reader must supply it at assembly time.
macro_rules! system_register_reader {
  ($name:ident, $register:literal) => {
    pub fn $name() -> u64 {
      let value: u64;
      unsafe {
        asm!(
          concat!("mrs {value}, ", $register),
          value = out(reg) value,
          options(nomem, nostack, preserves_flags),
        );
      }
      value
    }
  };
}

system_register_reader!(read_midr, "MIDR_EL1");
system_register_reader!(read_mpidr, "MPIDR_EL1");
system_register_reader!(read_pfr0, "ID_AA64PFR0_EL1");
system_register_reader!(read_mmfr0, "ID_AA64MMFR0_EL1");
system_register_reader!(read_isar0, "ID_AA64ISAR0_EL1");
system_register_reader!(read_sctlr, "SCTLR_EL1");
system_register_reader!(read_mair, "MAIR_EL1");
system_register_reader!(read_tcr, "TCR_EL1");
system_register_reader!(read_ttbr0, "TTBR0_EL1");
system_register_reader!(read_ttbr1, "TTBR1_EL1");
system_register_reader!(read_clidr, "CLIDR_EL1");
system_register_reader!(read_ccsidr, "CCSIDR_EL1");
// Cortex-A53 CPUECTLR_EL1 requires the numeric encoding in LLVM assembly.
#[cfg(feature = "rpi3")]
system_register_reader!(read_cpuectlr, "S3_1_C15_C2_1");

// MSR writes to a system register. The register name is part of the instruction,
// so each writer must supply it at assembly time.
macro_rules! system_register_writer {
  ($name:ident, $register:literal) => {
    #[doc = concat!("Writes `", $register, "`.")]
    ///
    /// # Safety
    ///
    /// The caller must have permission to write this register, supply a value
    /// valid for the CPU and translation regime, and perform any required
    /// synchronization before relying on the new configuration.
    pub unsafe fn $name(value: u64) {
      unsafe {
        asm!(
          concat!("msr ", $register, ", {value}"),
          value = in(reg) value,
          options(nostack, preserves_flags),
        );
      }
    }
  };
}

system_register_writer!(write_mair, "MAIR_EL1");
system_register_writer!(write_tcr, "TCR_EL1");
system_register_writer!(write_ttbr0, "TTBR0_EL1");
system_register_writer!(write_ttbr1, "TTBR1_EL1");
system_register_writer!(write_sctlr, "SCTLR_EL1");
system_register_writer!(write_csselr, "CSSELR_EL1");
#[cfg(feature = "rpi3")]
system_register_writer!(write_cpuectlr, "S3_1_C15_C2_1");

#[cfg(feature = "rpi3")]
pub fn data_cache_enabled() -> bool {
  let value: u64;
  unsafe { asm!("mrs {0}, SCTLR_EL1", out(reg) value, options(nostack, preserves_flags)) };
  value.get_bit::<SCTLR_DATA_CACHE_INDEX>()
}

/// # Safety
/// The address must identify a valid cache line owned by the caller.
#[cfg(feature = "rpi3")]
pub unsafe fn clean_invalidate_data_cache_line(address: usize) {
  unsafe { asm!("dc civac, {0}", in(reg) address, options(nostack, preserves_flags)) };
}

/// # Safety
/// The address must identify a valid cache line with no CPU writes to preserve.
#[cfg(feature = "rpi3")]
pub unsafe fn invalidate_data_cache_line(address: usize) {
  unsafe { asm!("dc ivac, {0}", in(reg) address, options(nostack, preserves_flags)) };
}
