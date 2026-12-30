use core::cell::UnsafeCell;

pub struct StaticCell<T> {
  value: UnsafeCell<T>,
  taken: UnsafeCell<bool>,
}

// SAFETY: Mutable access is granted only once,
// and callers must synchronize all calls to take().
unsafe impl<T: Send> Sync for StaticCell<T> {}

impl<T> StaticCell<T> {
  pub const fn new(value: T) -> Self {
    Self {
      value: UnsafeCell::new(value),
      taken: UnsafeCell::new(false),
    }
  }

  /// Acquires exclusive mutable access to the stored value.
  ///
  /// Returns `None` if the value has already been acquired.
  ///
  /// # Safety
  ///
  /// All calls to this method must be serialized.
  /// No other execution context may concurrently acquire
  /// the cell.
  #[expect(
    clippy::mut_from_ref,
    reason = "The cell grants exclusive mutable access only once"
  )]
  pub unsafe fn take(&'static self) -> Option<&'static mut T> {
    unsafe {
      if *self.taken.get() {
        return None;
      }

      *self.taken.get() = true;

      Some(&mut *self.value.get())
    }
  }
}
