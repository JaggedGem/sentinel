//! Only foreground progress reloads the watchdog. A working interrupt handler must not hide
//! a stalled shell. Service deadlines use architectural counter ticks.
//!
//! References
//! - [Linux v6.12, Watchdog reset and reload](https://github.com/torvalds/linux/blob/v6.12/drivers/watchdog/bcm2835_wdt.c#L27-L116)
//! - [Wait deadline selection](../../sync/wait.rs#L31)

use core::time::Duration;

use crate::{
  arch::aarch64::{
    cpu::{self, data_sync_barrier},
    timer,
  },
  drivers::bcm2835_pm::{Watchdog, WatchdogError},
  sync::critical_section::IrqMutex,
  time::Clock,
};

const DEFAULT_TIMEOUT_MILLIS: u32 = 10_000;
const MIN_TIMEOUT_MILLIS: u32 = 5_000;
const FEED_INTERVAL_MILLIS: u32 = 1_000;
const RESET_TIMEOUT_MILLIS: u32 = 1;

pub enum WatchdogStatus {
  Uninitialized,
  Disabled {
    timeout_millis: u32,
  },
  Enabled {
    timeout_millis: u32,
    remaining_millis: u32,
    next_feed_in_ticks: u64,
  },
}

pub(super) enum ResetKind {
  Reboot,
  FirmwareHalt,
}

struct WatchdogState {
  device: Watchdog,
  feed_interval_ticks: u64,
  next_feed_deadline: Option<u64>,
}

static WATCHDOG: IrqMutex<Option<WatchdogState>> = IrqMutex::new(None);

impl WatchdogState {
  fn reload(&mut self) {
    self.device.feed();
    self.next_feed_deadline = Some(calculate_next_deadline(self.feed_interval_ticks));
  }
}

fn calculate_next_deadline(feed_interval_ticks: u64) -> u64 {
  let now = timer::counter();

  now
    .checked_add(feed_interval_ticks)
    .expect("Timer deadline overflow")
}

pub fn init(clock: &Clock) {
  WATCHDOG.with(|wdog| {
    // panic if the watchdog was already initialized
    if wdog.is_some() {
      panic!("Watchdog already initialized")
    }

    let feed_interval_ticks =
      clock.duration_to_ticks(Duration::from_millis(FEED_INTERVAL_MILLIS as u64));

    let device = Watchdog::new(DEFAULT_TIMEOUT_MILLIS).expect("Invalid default timeout");

    device.enable();

    *wdog = Some(WatchdogState {
      device,
      feed_interval_ticks,
      next_feed_deadline: Some(calculate_next_deadline(feed_interval_ticks)),
    })
  })
}

/// Services the watchdog when its feeding deadline becomes due.
///
/// Must only be called from normal foreground execution,
/// never from interrupt or exception handlers.
pub fn service() {
  WATCHDOG.with(|slot| {
    let Some(watchdog) = slot.as_mut() else {
      return;
    };
    let Some(deadline) = watchdog.next_feed_deadline else {
      return;
    };

    let now = timer::counter();
    if now >= deadline {
      watchdog.reload();
    }
  });
}

pub fn next_feed_deadline() -> Option<u64> {
  WATCHDOG.with(|slot| slot.as_ref().and_then(|wdog| wdog.next_feed_deadline))
}

pub fn enable() {
  WATCHDOG.with(|wdog| {
    let wdog = wdog
      .as_mut()
      .expect("Tried to enable watchdog before initialization");

    if wdog.device.is_running() {
      return;
    }

    wdog.device.enable();

    wdog.next_feed_deadline = Some(calculate_next_deadline(wdog.feed_interval_ticks));
  })
}

pub fn disable() {
  WATCHDOG.with(|wdog| {
    let wdog = wdog
      .as_mut()
      .expect("Tried to disable watchdog before initialization");

    wdog.next_feed_deadline = None;

    if !wdog.device.is_running() {
      return;
    }

    wdog.device.disable();
  })
}

pub fn feed() {
  WATCHDOG.with(|slot| {
    let wdog = slot
      .as_mut()
      .expect("Tried to manually feed the watchdog before initialization");

    if !wdog.device.is_running() {
      return;
    }

    wdog.reload();
  })
}

pub fn set_timeout(millis: u32) -> Result<(), WatchdogError> {
  if millis < MIN_TIMEOUT_MILLIS {
    return Err(WatchdogError::TimeoutTooShort);
  }

  WATCHDOG.with(|slot| {
    let wdog = slot
      .as_mut()
      .expect("Tried to change the watchdog timeout before initialization");

    wdog.device.set_timeout(millis)?;

    wdog.next_feed_deadline = if wdog.device.is_running() {
      Some(calculate_next_deadline(wdog.feed_interval_ticks))
    } else {
      None
    };

    Ok(())
  })
}

pub fn status() -> WatchdogStatus {
  WATCHDOG.with(|slot| {
    let Some(wdog) = slot else {
      return WatchdogStatus::Uninitialized;
    };

    match wdog.device.remaining_millis() {
      Some(millis) => {
        let now = timer::counter();
        let next_feed_in_ticks = wdog
          .next_feed_deadline
          .expect("Running watchdog must have a feed deadline")
          .saturating_sub(now);

        WatchdogStatus::Enabled {
          timeout_millis: wdog.device.timeout_millis(),
          remaining_millis: millis,
          next_feed_in_ticks,
        }
      }

      None => WatchdogStatus::Disabled {
        timeout_millis: wdog.device.timeout_millis(),
      },
    }
  })
}

/// Configures the hardware watchdog to perform an intentional reset.
///
/// The caller must prepare the power transition and mask
/// exceptions before invoking this function.
pub(super) fn force_reset(kind: ResetKind) -> ! {
  WATCHDOG.with(|slot| {
    let wdog = slot
      .as_mut()
      .expect("Tried to force a reset before initialization");

    wdog.device.disable();

    wdog.next_feed_deadline = None;

    match kind {
      ResetKind::FirmwareHalt => {
        wdog.device.request_firmware_halt();
        data_sync_barrier();
      }
      ResetKind::Reboot => {}
    }

    wdog
      .device
      .set_timeout(RESET_TIMEOUT_MILLIS)
      .expect("Invalid reset timeout");

    wdog.device.enable();
  });

  data_sync_barrier();

  cpu::halt();
}
