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
