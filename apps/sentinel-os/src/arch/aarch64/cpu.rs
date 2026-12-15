use core::arch::asm;

pub fn current_el() -> u8 {
  let value: u64;

  unsafe {
    asm!(
        "mrs {value}, CurrentEL",
        value = out(reg) value,
        options(nomem, nostack, preserves_flags)
    );
  }

  ((value >> 2) & 0b11) as u8
}

pub fn halt() -> ! {
  mask_exceptions();

  unsafe {
    asm!(
      "msr DAIFSet, #0xf",
      options(nomem, nostack, preserves_flags)
    );
  }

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

pub fn mask_exceptions() {
  unsafe {
    asm!(
      "msr DAIFSet, #0xf",
      options(nomem, nostack, preserves_flags)
    );
  }
}

#[cfg(feature = "qemu-virt")]
#[inline]
pub fn data_sync_barrier() {
  unsafe {
    asm!("dsb sy", options(nostack, preserves_flags));
  }
}

#[cfg(feature = "qemu-virt")]
#[inline]
pub fn wait_for_interrupt() {
  unsafe {
    asm!("dsb sy", "wfi", options(nostack, preserves_flags));
  }
}
