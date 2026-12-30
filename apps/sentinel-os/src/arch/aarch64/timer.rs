//! Use the physical architectural timer. CNTFRQ reports ticks per second, CNTPCT reads the
//! counter and CNTP_CVAL holds an absolute comparison value.
//!
//! References
//! - [Arm Generic Timer §3.2, physical timer register names](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf#page=8)
//! - [Arm Generic Timer §3.3, comparator and control bits](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf#page=9)

use sentinel_bitops::BitOps;

use core::arch::asm;

// CNTP_CTL controls the physical timer. IMASK suppresses interrupt
// delivery while ISTATUS reports whether the enabled timer has expired.
const ENABLE: u64 = sentinel_bitops::bit_mask!(u64, 0);
const IMASK_INDEX: u32 = 1;
const IMASK: u64 = sentinel_bitops::bit_mask!(u64, IMASK_INDEX);
const ISTATUS: u64 = sentinel_bitops::bit_mask!(u64, 2);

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

pub fn enable(interrupt_enabled: bool) {
  let mut control = ENABLE;

  control.write_bit::<IMASK_INDEX>(!interrupt_enabled);

  write_control(control);
}

pub fn disable() {
  write_control(IMASK);
}

pub fn is_expired() -> bool {
  let control = read_control();

  control.has_all(ENABLE | ISTATUS)
}
