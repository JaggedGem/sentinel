//! Power management (PM) watchdog. RSTC controls reset, RSTS records reset status and WDOG
//! counts down in units of 1/65536 second.
//!
//! References
//! - [Linux v6.12, BCM2835 watchdog control and reload](https://github.com/torvalds/linux/blob/v6.12/drivers/watchdog/bcm2835_wdt.c#L27-L116)
//! - [Linux v6.12, Firmware halt convention](https://github.com/torvalds/linux/blob/v6.12/drivers/watchdog/bcm2835_wdt.c#L153-L178)

use sentinel_bitops::{BitField, BitOps, bit_mask, field_mask};

use crate::mmio::{read_volatile, write_volatile};

const PM_BASE: usize = 0x3F10_0000;

const PM_PASSWORD: u32 = 0x5a000000;

// reset control register
const PM_RSTC: usize = PM_BASE + 0x1c;
// reset status register
const PM_RSTS: usize = PM_BASE + 0x20;
// watchdog timer
const PM_WDOG: usize = PM_BASE + 0x24;
// mask to keep only the 20 least significant bits
const PM_WDOG_TIME_MASK: u32 = field_mask!(u32, 0, 20);
// WRCFG selects the watchdog reset configuration within RSTC.
const RSTC_WRCFG: BitField = BitField::new(4, 2);
const WRCFG_FULL_RESET: u32 = 0b10;
const PM_RSTC_WRCFG_FULL_RESET: u32 = WRCFG_FULL_RESET << RSTC_WRCFG.offset;
// mask to set bit 1 and 8 -- used to stop the watchdog timeout
const PM_RSTC_RESET: u32 = bit_mask!(u32, 1) | bit_mask!(u32, 8);
// mask to set bits required to halt the rpi
const PM_RSTS_RPI_HALT: u32 = 0x555;

const fn millis_to_wdog_ticks(millis: u32) -> u64 {
  ((millis as u64) << 16) / 1000
}

const fn wdog_ticks_to_millis(ticks: u32) -> u32 {
  (ticks * 1000) >> 16
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogError {
  TimeoutTooShort,
  TimeoutTooLong,
}

pub struct Watchdog {
  timeout_ticks: u32,
}

impl Watchdog {
  fn convert_and_validate(millis: u32) -> Result<u32, WatchdogError> {
    let ticks = millis_to_wdog_ticks(millis);
    if ticks == 0 {
      return Err(WatchdogError::TimeoutTooShort);
    } else if ticks > PM_WDOG_TIME_MASK as u64 {
      return Err(WatchdogError::TimeoutTooLong);
    }

    Ok(ticks as u32)
  }

  pub fn new(timeout_millis: u32) -> Result<Self, WatchdogError> {
    Ok(Self {
      timeout_ticks: Self::convert_and_validate(timeout_millis)?,
    })
  }

  fn reload_counter(&self) {
    unsafe {
      write_volatile(
        PM_WDOG as *mut u32,
        PM_PASSWORD | self.timeout_ticks.get_mask(PM_WDOG_TIME_MASK),
      )
    }
  }

  pub fn set_timeout(&mut self, millis: u32) -> Result<(), WatchdogError> {
    self.timeout_ticks = Self::convert_and_validate(millis)?;

    // update the hardware counter only if the watchdog is currently running
    if self.is_running() {
      self.reload_counter();
    }

    Ok(())
  }

  pub fn enable(&self) {
    // update the timeout on the hardware side
    self.reload_counter();

    // enable the watchdog
    unsafe {
      let mut control = read_volatile(PM_RSTC as *const u32);
      control.set_field::<{ RSTC_WRCFG.offset }, { RSTC_WRCFG.width }>(WRCFG_FULL_RESET);
      control.set_mask(PM_PASSWORD);
      write_volatile(PM_RSTC as *mut u32, control);
    }
  }

  pub fn disable(&self) {
    unsafe {
      write_volatile(PM_RSTC as *mut u32, PM_PASSWORD | PM_RSTC_RESET);
    }
  }

  pub fn remaining_millis(&self) -> Option<u32> {
    if self.is_running() {
      let ticks = unsafe { read_volatile(PM_WDOG as *const u32).get_mask(PM_WDOG_TIME_MASK) };
      return Some(wdog_ticks_to_millis(ticks));
    }

    None
  }

  pub fn is_running(&self) -> bool {
    let cur = unsafe { read_volatile(PM_RSTC as *const u32) };
    cur.has_any(PM_RSTC_WRCFG_FULL_RESET)
  }

  pub fn timeout_millis(&self) -> u32 {
    wdog_ticks_to_millis(self.timeout_ticks)
  }

  pub fn feed(&self) {
    if self.is_running() {
      self.reload_counter();
    }
  }

  // there's no actual power off for the rpi so instead we're gonna enter a low power state
  pub fn request_firmware_halt(&self) {
    unsafe {
      let mut status = read_volatile(PM_RSTS as *const u32);
      status.set_mask(PM_PASSWORD | PM_RSTS_RPI_HALT);
      write_volatile(PM_RSTS as *mut u32, status);
    }
  }
}
