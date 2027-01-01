#![allow(dead_code, unfulfilled_lint_expectations)]

#[path = "os-src/memory"]
mod memory {
  pub mod address;
}
#[path = "os-src/arch"]
mod arch {
  pub mod aarch64 {
    pub mod mmu {
      mod level;
      pub use level::TranslationLevel;
    }
    pub mod exceptions {
      pub mod abort;
      pub mod context;
    }
  }
}

use arch::aarch64::{
  exceptions::{
    abort::{AccessType, FaultStatus::*, MemoryFault},
    context::ExceptionContext,
  },
  mmu::TranslationLevel::*,
};
use memory::address::{MemoryAddress, VirtAddr};

fn context(ec: u64, iss: u64) -> ExceptionContext {
  ExceptionContext {
    registers: [0; 31],
    vector: 4,
    esr: (ec << 26) | iss,
    elr: 0,
    spsr: 0,
    far: 0x1234_5678,
  }
}

#[test]
fn all_data_fault_codes_preserve_unsupported_values() {
  for fsc in 0..64 {
    let expected = match fsc {
      0 => AddressSizeAtTtbrOrLevelZero,
      1 => AddressSize(L1),
      2 => AddressSize(L2),
      3 => AddressSize(L3),
      5 => Translation(L1),
      6 => Translation(L2),
      7 => Translation(L3),
      9 => AccessFlag(L1),
      10 => AccessFlag(L2),
      11 => AccessFlag(L3),
      13 => Permission(L1),
      14 => Permission(L2),
      15 => Permission(L3),
      0x10 => ExternalAbortNotOnWalk,
      0x15 => ExternalAbortOnWalk(L1),
      0x16 => ExternalAbortOnWalk(L2),
      0x17 => ExternalAbortOnWalk(L3),
      0x21 => Alignment,
      _ => Unknown(fsc),
    };
    let fault = MemoryFault::decode(&context(0x25, u64::from(fsc))).unwrap();
    assert_eq!(fault.status, expected, "FSC {fsc:#x}");
    assert_eq!(fault.access_type, AccessType::Read);
  }
}

#[test]
fn uses_saved_far_and_respects_access_and_class() {
  let ctx = context(0x25, (1 << 6) | 0x0f);
  let fault = MemoryFault::decode(&ctx).unwrap();
  assert_eq!(fault.access_type, AccessType::Write);
  assert_eq!(fault.status, Permission(L3));
  assert_eq!(fault.address, Some(VirtAddr::new(ctx.far as usize)));
  let fault = MemoryFault::decode(&context(0x21, 0x21)).unwrap();
  assert_eq!(fault.access_type, AccessType::Execute);
  assert_eq!(fault.status, Unknown(0x21));
  for ec in [0, 0x20, 0x24] {
    assert!(MemoryFault::decode(&context(ec, 7)).is_none());
  }
}

#[test]
fn fnv_only_invalidates_external_aborts_outside_table_walks() {
  const FNV: u64 = 1 << 10;
  for ec in [0x21, 0x25] {
    for fsc in [0x00, 0x05, 0x09, 0x0f, 0x10, 0x15] {
      for flag in [0, FNV] {
        let ctx = context(ec, flag | fsc);
        let fault = MemoryFault::decode(&ctx).unwrap();
        let expected = if fsc == 0x10 && flag == FNV {
          None
        } else {
          Some(VirtAddr::new(ctx.far as usize))
        };
        assert_eq!(fault.address, expected, "EC {ec:#x}, ISS {:#x}", flag | fsc);
      }
    }
  }
}

#[test]
fn unsupported_levels_and_reserved_codes_do_not_claim_a_valid_address() {
  for ec in [0x21, 0x25] {
    for fsc in [0x04, 0x08, 0x0c, 0x14, 0x22, 0x3f] {
      let fault = MemoryFault::decode(&context(ec, fsc)).unwrap();
      assert_eq!(fault.status, Unknown(fsc as u8));
      assert_eq!(fault.address, None);
    }
  }
}

#[test]
fn alignment_address_is_only_decoded_for_data_aborts() {
  let data = context(0x25, 0x21);
  let fault = MemoryFault::decode(&data).unwrap();
  assert_eq!(fault.address, Some(VirtAddr::new(data.far as usize)));
  let instruction = MemoryFault::decode(&context(0x21, 0x21)).unwrap();
  assert_eq!(instruction.address, None);
}
