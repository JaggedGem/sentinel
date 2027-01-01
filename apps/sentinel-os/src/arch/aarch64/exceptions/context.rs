use core::fmt;

use sentinel_bitops::{BitField, BitOps};

const ESR_EXCEPTION_CLASS: BitField = BitField::new(26, 6);
const ESR_ISS: BitField = BitField::new(0, 25);

/// Stack frame shared with the assembly entry code. ELR holds the exception
/// return address, SPSR the saved program status and FAR the fault address
/// when the syndrome indicates a valid address.
#[derive(Debug)]
#[repr(C, align(16))]
pub struct ExceptionContext {
  pub registers: [u64; 31],

  pub vector: u64,

  pub esr: u64,
  pub elr: u64,
  pub spsr: u64,
  pub far: u64,
}

const _: () = {
  use core::mem::{align_of, offset_of, size_of};

  assert!(size_of::<ExceptionContext>() == 288);
  assert!(align_of::<ExceptionContext>() == 16);

  assert!(offset_of!(ExceptionContext, registers) == 0);
  assert!(offset_of!(ExceptionContext, vector) == 248);
  assert!(offset_of!(ExceptionContext, esr) == 256);
  assert!(offset_of!(ExceptionContext, elr) == 264);
  assert!(offset_of!(ExceptionContext, spsr) == 272);
  assert!(offset_of!(ExceptionContext, far) == 280);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExceptionKind {
  Synchronous,
  Irq,
  Fiq,
  SError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExceptionSource {
  CurrentElSp0,
  CurrentElSpx,
  LowerElAArch64,
  LowerElAArch32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExceptionClass {
  UnknownReason,
  TrappedWfiWfe,
  SupervisorCall,
  TrappedSystemRegisterAccess,
  InstructionAbortLowerEl,
  InstructionAbortCurrentEl,
  PcAlignmentFault,
  DataAbortLowerEl,
  DataAbortCurrentEl,
  SpAlignmentFault,
  SError,
  BreakpointInstruction,
  Unhandled,
}

impl fmt::Display for ExceptionClass {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::UnknownReason => "Unknown reason",
      Self::TrappedWfiWfe => "Trapped WFI/WFE",
      Self::SupervisorCall => "Supervisor call",
      Self::TrappedSystemRegisterAccess => "Trapped system register access",
      Self::InstructionAbortLowerEl => "Instruction abort from lower EL",
      Self::InstructionAbortCurrentEl => "Instruction abort from current EL",
      Self::PcAlignmentFault => "PC alignment fault",
      Self::DataAbortLowerEl => "Data abort from lower EL",
      Self::DataAbortCurrentEl => "Data abort from current EL",
      Self::SpAlignmentFault => "SP alignment fault",
      Self::SError => "SError",
      Self::BreakpointInstruction => "Breakpoint instruction",
      Self::Unhandled => "Unhandled exception class",
    })
  }
}

impl ExceptionContext {
  pub fn kind(&self) -> ExceptionKind {
    match self.vector % 4 {
      0 => ExceptionKind::Synchronous,
      1 => ExceptionKind::Irq,
      2 => ExceptionKind::Fiq,
      3 => ExceptionKind::SError,
      _ => unreachable!(),
    }
  }

  pub fn source(&self) -> ExceptionSource {
    match self.vector / 4 {
      0 => ExceptionSource::CurrentElSp0,
      1 => ExceptionSource::CurrentElSpx,
      2 => ExceptionSource::LowerElAArch64,
      3 => ExceptionSource::LowerElAArch32,
      _ => unreachable!(),
    }
  }

  pub fn ec(&self) -> u8 {
    self
      .esr
      .get_field::<{ ESR_EXCEPTION_CLASS.offset }, { ESR_EXCEPTION_CLASS.width }>() as u8
  }

  pub fn exception_class(&self) -> ExceptionClass {
    match self.ec() {
      0x00 => ExceptionClass::UnknownReason,
      0x01 => ExceptionClass::TrappedWfiWfe,
      0x15 => ExceptionClass::SupervisorCall,
      0x18 => ExceptionClass::TrappedSystemRegisterAccess,
      0x20 => ExceptionClass::InstructionAbortLowerEl,
      0x21 => ExceptionClass::InstructionAbortCurrentEl,
      0x22 => ExceptionClass::PcAlignmentFault,
      0x24 => ExceptionClass::DataAbortLowerEl,
      0x25 => ExceptionClass::DataAbortCurrentEl,
      0x26 => ExceptionClass::SpAlignmentFault,
      0x2F => ExceptionClass::SError,
      0x3C => ExceptionClass::BreakpointInstruction,
      _ => ExceptionClass::Unhandled,
    }
  }

  pub fn iss(&self) -> u32 {
    self
      .esr
      .get_field::<{ ESR_ISS.offset }, { ESR_ISS.width }>() as u32
  }
}
