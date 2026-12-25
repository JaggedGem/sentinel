/* WRCFG stands for "watchdog reset configuration"  */

use core::ptr::{read_volatile, write_volatile};

const PM_BASE: usize = 0x3F10_0000;

const PM_PASSWORD: u32 = 0x5a000000;

// reset control register
const PM_RSTC: usize = PM_BASE + 0x1c;
// reset status register
const PM_RSTS: usize = PM_BASE + 0x20;
// watchdog timer
const PM_WDOG: usize = PM_BASE + 0x24;
// mask to keep only the 20 least significant bits
const PM_WDOG_TIME_MASK: u32 = 0x000fffff;
// mask to clear bits 4 and 5
const PM_RSTC_WRCFG_CLR: u32 = 0xffffffcf;
// mask to set bit 5 signifying a full reset on watchdog timeout
const PM_RSTC_WRCFG_FULL_RESET: u32 = 0x00000020;
// mask to set bit 1 and 8 -- used to stop the watchdog timeout
const PM_RSTC_RESET: u32 = 0x00000102;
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
        PM_PASSWORD | (self.timeout_ticks & PM_WDOG_TIME_MASK),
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
      let cur = read_volatile(PM_RSTC as *const u32);
      write_volatile(
        PM_RSTC as *mut u32,
        PM_PASSWORD | (cur & PM_RSTC_WRCFG_CLR) | PM_RSTC_WRCFG_FULL_RESET,
      );
    }
  }

  pub fn disable(&self) {
    unsafe {
      write_volatile(PM_RSTC as *mut u32, PM_PASSWORD | PM_RSTC_RESET);
    }
  }

  pub fn remaining_millis(&self) -> Option<u32> {
    if self.is_running() {
      let ticks = unsafe { read_volatile(PM_WDOG as *const u32) & PM_WDOG_TIME_MASK };
      return Some(wdog_ticks_to_millis(ticks));
    }

    None
  }

  pub fn is_running(&self) -> bool {
    let cur = unsafe { read_volatile(PM_RSTC as *const u32) };
    cur & PM_RSTC_WRCFG_FULL_RESET != 0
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
      let val = read_volatile(PM_RSTS as *const u32);
      write_volatile(PM_RSTS as *mut u32, val | (PM_PASSWORD | PM_RSTS_RPI_HALT));
    }
  }
}
