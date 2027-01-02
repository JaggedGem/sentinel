//! Serialize foreground and interrupt request (IRQ) access on the boot core. Masking local
//! interrupts provides no exclusion between cores.
//!
//! References
//! - [Interrupt mask save and restore](../arch/aarch64/exceptions.rs#L92)
//! - [Secondary core parking](../arch/aarch64/boot.s#L145)

use core::cell::RefCell;

use crate::arch::aarch64::exceptions::{restore_irq_mask, save_and_disable_irq};

/// Runs a short operation with local IRQs masked and restores the caller's mask.
/// The operation must leave IRQs masked until it returns.
pub fn with<T>(operation: impl FnOnce() -> T) -> T {
  struct RestoreIrqMask(bool);

  impl Drop for RestoreIrqMask {
    fn drop(&mut self) {
      // SAFETY: This is the mask saved on entry to this scope.
      unsafe { restore_irq_mask(self.0) };
    }
  }

  let _restore = RestoreIrqMask(save_and_disable_irq());
  operation()
}

/// Protects data shared between normal execution and IRQ handlers on CPU 0.
pub struct IrqMutex<T>(RefCell<T>);

// SAFETY: Only CPU 0 runs kernel code. All accesses mask IRQs, and FIQ and
// other exception handlers cannot access this data. RefCell also prevents
// aliasing if normal code recursively borrows the same value.
unsafe impl<T: Send> Sync for IrqMutex<T> {}

impl<T> IrqMutex<T> {
  pub const fn new(value: T) -> Self {
    Self(RefCell::new(value))
  }

  pub fn with<R>(&self, operation: impl FnOnce(&mut T) -> R) -> R {
    with(|| operation(&mut self.0.borrow_mut()))
  }
}
