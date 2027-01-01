//! Install the vector base address register (VBAR) and decode the exception syndrome
//! register (ESR). EC is the exception class and ISS the instruction-specific syndrome.
//!
//! References
//! - [Cortex-A53 §4.3.57, exception syndrome fields (ESR_EL1)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=158)
//! - [Saved registers and vector slots](vectors.s#L78)

mod abort;
mod context;

pub use abort::MemoryFault;
pub use context::*;

use sentinel_bitops::BitOps;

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
global_asm!(include_str!("../vectors.s"), options(raw));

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
      println!("  Class: {}", ctx.exception_class());
      println!("  ISS: {:#010x}", ctx.iss());
      if matches!(ctx.kind(), ExceptionKind::Synchronous)
        && let Some(fault) = MemoryFault::decode(ctx)
      {
        crate::print_memory_fault(&fault);
      }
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
