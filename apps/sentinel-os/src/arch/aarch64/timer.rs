use core::arch::asm;

#[cfg(feature = "qemu-virt")]
const ENABLE: u64 = 1 << 0;
const IMASK: u64 = 1 << 1;
#[cfg(feature = "qemu-virt")]
const ISTATUS: u64 = 1 << 2;

#[inline]
pub fn frequency() -> u64 {
  let value: u64;

  unsafe {
    asm!(
        "mrs {value}, CNTFRQ_EL0",
        value = out(reg) value,
        options(nomem, nostack, preserves_flags),
    );
  }

  value
}

#[inline]
pub fn counter() -> u64 {
  let value: u64;

  unsafe {
    asm!(
        "isb",
        "mrs {value}, CNTPCT_EL0",
        value = out(reg) value,
        options(nostack, preserves_flags),
    );
  }

  value
}

#[cfg(feature = "qemu-virt")]
#[inline]
pub fn set_compare_value(value: u64) {
  unsafe {
    asm!(
        "msr CNTP_CVAL_EL0, {value}",
        "isb",
        value = in(reg) value,
        options(nostack, preserves_flags),
    );
  }
}

#[cfg(feature = "qemu-virt")]
#[inline]
fn read_control() -> u64 {
  let value: u64;

  unsafe {
    asm!(
        "mrs {value}, CNTP_CTL_EL0",
        value = out(reg) value,
        options(nostack, preserves_flags),
    );
  }

  value
}

#[inline]
fn write_control(value: u64) {
  unsafe {
    asm!(
        "msr CNTP_CTL_EL0, {value}",
        "isb",
        value = in(reg) value,
        options(nostack, preserves_flags),
    );
  }
}

#[cfg(feature = "qemu-virt")]
pub fn enable(interrupt_enabled: bool) {
  let mut control = ENABLE;

  if !interrupt_enabled {
    control |= IMASK;
  }

  write_control(control);
}

pub fn disable() {
  write_control(IMASK);
}

#[cfg(feature = "qemu-virt")]
pub fn is_expired() -> bool {
  let control = read_control();

  control & ENABLE != 0 && control & ISTATUS != 0
}
