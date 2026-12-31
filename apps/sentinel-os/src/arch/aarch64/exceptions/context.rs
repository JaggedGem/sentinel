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

  pub fn exception_class_name(&self) -> &'static str {
    match self.ec() {
      0x00 => "Unknown reason",
      0x01 => "Trapped WFI/WFE",
      0x15 => "Supervisor call",
      0x18 => "Trapped system register access",
      0x20 => "Instruction abort from lower EL",
      0x21 => "Instruction abort from current EL",
      0x22 => "PC alignment fault",
      0x24 => "Data abort from lower EL",
      0x25 => "Data abort from current EL",
      0x26 => "SP alignment fault",
      0x2F => "SError",
      0x3C => "Breakpoint instruction",
      _ => "Unhandled exception class",
    }
  }

  pub fn iss(&self) -> u32 {
    self
      .esr
      .get_field::<{ ESR_ISS.offset }, { ESR_ISS.width }>() as u32
  }
}
