//! Install the vector base address register (VBAR) and decode the exception syndrome
//! register (ESR). EC is the exception class and ISS the instruction-specific syndrome.
//!
//! References
//! - [Cortex-A53 §4.3.57, exception syndrome fields (ESR_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=158)
//! - [Saved registers and vector slots](vectors.s#L78)

use sentinel_bitops::{BitField, BitOps};

use core::arch::{asm, global_asm};

use crate::{
  arch::aarch64::cpu::{halt, mask_exceptions},
  drivers::uart,
  println,
};

// DAIF masks debug, asynchronous error, interrupt request (IRQ) and fast
// interrupt request (FIQ) exceptions. DAIFSet/Clr use a four-bit immediate,
// so the I bit at register position 7 is bit 1 in the instruction.
const DAIF_IRQ_MASK_INDEX: u32 = 7;
const ESR_EXCEPTION_CLASS: BitField = BitField::new(26, 6);
const ESR_ISS: BitField = BitField::new(0, 25);

global_asm!(include_str!("vectors.s"), options(raw));

unsafe extern "C" {
  static __exception_vectors: u8;
}

/// Installs the EL1 exception vector table.
///
/// # Safety
/// The CPU must execute at EL1 with a valid stack.
pub unsafe fn init() {
  unsafe {
    let address = &raw const __exception_vectors as u64;

    asm!(
        "msr VBAR_EL1, {address}",
        "isb",
        address = in(reg) address,
        options(nostack, preserves_flags)
    );
  }
}

#[unsafe(no_mangle)]
extern "C" fn exception_handler(context: &ExceptionContext) -> ! {
  match context.kind() {
    ExceptionKind::Synchronous => handle_synchronous(context),
    ExceptionKind::Irq => handle_irq(context),
    ExceptionKind::Fiq => handle_fiq(context),
    ExceptionKind::SError => handle_serror(context),
  }
}

fn handle_synchronous(ctx: &ExceptionContext) -> ! {
  fatal_exception("Synchronous exception", ctx)
}

// The IRQ mask instructions are compiler memory barriers. ISB makes the
// PSTATE change effective before subsequent instructions execute.
/// # Safety
/// There must be no active IRQ-masked critical section on this CPU.
#[inline]
pub unsafe fn enable_irq() {
  unsafe {
    asm!("msr daifclr, #2", "isb", options(nostack, preserves_flags));
  }
}

#[inline]
pub fn disable_irq() {
  unsafe {
    asm!("msr daifset, #2", "isb", options(nostack, preserves_flags));
  }
}

#[inline]
pub fn irq_is_masked() -> bool {
  let daif: u64;

  unsafe {
    asm!("mrs {daif}, daif", daif = out(reg) daif, options(nostack, preserves_flags));
  }

  daif.get_bit::<DAIF_IRQ_MASK_INDEX>()
}

#[inline]
pub fn save_and_disable_irq() -> bool {
  let was_masked = irq_is_masked();
  disable_irq();
  was_masked
}

#[inline]
/// # Safety
/// The supplied mask must be the saved mask for the IRQ-masked scope being left.
pub unsafe fn restore_irq_mask(was_masked: bool) {
  if was_masked {
    disable_irq();
  } else {
    unsafe { enable_irq() };
  }
}

fn handle_irq(ctx: &ExceptionContext) -> ! {
  fatal_exception("Unexpected IRQ", ctx)
}

fn handle_fiq(ctx: &ExceptionContext) -> ! {
  fatal_exception("Unexpected FIQ", ctx)
}

fn handle_serror(ctx: &ExceptionContext) -> ! {
  fatal_exception("System error", ctx)
}

fn fatal_exception(message: &str, ctx: &ExceptionContext) -> ! {
  mask_exceptions();

  println!();
  println!("========================================");
  println!("          SENTINELOS EXCEPTION");
  println!("========================================");

  println!("Reason: {}", message);
  println!("Kind:   {:?}", ctx.kind());
  println!("Source: {:?}", ctx.source());
  println!("Vector: {}", ctx.vector);

  println!();
  println!("System registers:");

  println!("  ESR:  {:#018x}", ctx.esr);
  println!("  ELR:  {:#018x}", ctx.elr);
  println!("  SPSR: {:#018x}", ctx.spsr);
  println!("  FAR:  {:#018x} (raw)", ctx.far);

  match ctx.kind() {
    ExceptionKind::Synchronous | ExceptionKind::SError => {
      let ec = ctx.ec();

      println!();
      println!("Exception syndrome:");
      println!("  EC:  {:#04x}", ec);
      println!("  Class: {}", ctx.exception_class_name());
      println!("  ISS: {:#010x}", ctx.iss());
    }
    _ => {}
  }

  println!();
  println!("General-purpose registers:");

  for (index, register) in ctx.registers.iter().enumerate() {
    println!("  x{:02}: {:#018x}", index, register);
  }

  println!();
  println!("Kernel halted.");

  uart::flush();

  halt()
}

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
