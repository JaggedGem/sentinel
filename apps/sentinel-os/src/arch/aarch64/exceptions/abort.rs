use sentinel_bitops::{BitField, BitOps};

use super::context::{ExceptionClass, ExceptionContext};
use crate::{
  arch::aarch64::mmu::TranslationLevel,
  memory::address::{MemoryAddress, VirtAddr},
};

const ISS_FSC_FIELD: BitField = BitField::new(0, 6);
const FSC_LEVEL_FIELD: BitField = BitField::new(0, 2);
const ISS_FNV_INDEX: u32 = 10;
const ISS_WNR_INDEX: u32 = 6;

#[derive(Debug, PartialEq, Eq)]
pub enum FaultStatus {
  AddressSizeAtTtbrOrLevelZero,
  AddressSize(TranslationLevel),
  Translation(TranslationLevel),
  AccessFlag(TranslationLevel),
  Permission(TranslationLevel),
  Alignment,
  ExternalAbortNotOnWalk,
  ExternalAbortOnWalk(TranslationLevel),
  Unknown(u8),
}

impl FaultStatus {
  /// Unsupported L0 translations and table walks retain the full FSC as Unknown.
  pub fn from_raw(fsc: u8) -> Self {
    let with_level = |fault: fn(TranslationLevel) -> Self| {
      let level =
        u32::from(fsc).get_field::<{ FSC_LEVEL_FIELD.offset }, { FSC_LEVEL_FIELD.width }>();
      TranslationLevel::from_raw(level as u8).map_or(Self::Unknown(fsc), fault)
    };

    match fsc {
      0x00 => Self::AddressSizeAtTtbrOrLevelZero,
      0x01..=0x03 => with_level(Self::AddressSize),
      0x04..=0x07 => with_level(Self::Translation),
      0x09..=0x0b => with_level(Self::AccessFlag),
      0x0d..=0x0f => with_level(Self::Permission),
      0x10 => Self::ExternalAbortNotOnWalk,
      0x14..=0x17 => with_level(Self::ExternalAbortOnWalk),
      0x21 => Self::Alignment,
      _ => Self::Unknown(fsc),
    }
  }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AccessType {
  Read,
  Write,
  Execute,
}

#[derive(Debug)]
pub struct MemoryFault {
  pub status: FaultStatus,
  pub access_type: AccessType,
  pub address: Option<VirtAddr>,
}

impl MemoryFault {
  /// Decodes current-EL instruction and data aborts only. Lower-EL aborts
  /// return None until SentinelOS supports EL0.
  pub fn decode(context: &ExceptionContext) -> Option<Self> {
    let class = context.exception_class();
    let iss = context.iss();
    let access_type = match class {
      ExceptionClass::InstructionAbortCurrentEl => AccessType::Execute,
      ExceptionClass::DataAbortCurrentEl if iss.get_bit::<ISS_WNR_INDEX>() => AccessType::Write,
      ExceptionClass::DataAbortCurrentEl => AccessType::Read,
      _ => return None,
    };

    let fsc = iss.get_field::<{ ISS_FSC_FIELD.offset }, { ISS_FSC_FIELD.width }>() as u8;
    let status = match (class, fsc) {
      // Alignment is a data abort only.
      (ExceptionClass::InstructionAbortCurrentEl, 0x21) => FaultStatus::Unknown(fsc),
      _ => FaultStatus::from_raw(fsc),
    };
    // ESR_EL1 defines FnV only for IFSC/DFSC 0x10. For unsupported
    // syndromes leave FAR in the raw dump without claiming a valid VA.
    let address = match status {
      FaultStatus::Unknown(_) => None,
      FaultStatus::ExternalAbortNotOnWalk if iss.get_bit::<ISS_FNV_INDEX>() => None,
      _ => Some(VirtAddr::new(context.far as usize)),
    };

    Some(Self {
      status,
      access_type,
      address,
    })
  }
}
