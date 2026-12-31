use crate::{
  machine::{exceptions::irq_is_masked, timer::*, watchdog::FEED},
  sync::{
    critical_section::{IrqMutex, with},
    static_cell::StaticCell,
    wait::*,
  },
  time::{Clock, alarm},
};
use pretty_assertions::assert_eq;
use std::time::Duration;

#[test]
fn ticks_round_up_and_elapsed_time_wraps() {
  HZ.set(3);
  NOW.set(u64::MAX - 1);
  let clock = Clock::new();
  assert_eq!(clock.frequency(), 3);
  NOW.set(2);
  assert_eq!(clock.uptime(), Duration::new(1, 333_333_333));
  assert_eq!(
    clock.ticks_to_duration(2),
    Duration::from_nanos(666_666_666)
  );
  for (ns, ticks) in [
    (0, 0),
    (1, 1),
    (333_333_333, 1),
    (333_333_334, 2),
    (1_000_000_000, 3),
  ] {
    assert_eq!(clock.duration_to_ticks(Duration::from_nanos(ns)), ticks);
  }
  assert_eq!(clock.deadline_after(Duration::from_secs(1)), 5);
}

#[test]
#[should_panic(expected = "Invalid timer frequency")]
fn invalid_frequency() {
  HZ.set(0);
  Clock::new();
}

#[test]
#[should_panic(expected = "Duration too large")]
fn ticks_overflow() {
  Clock::new().duration_to_ticks(Duration::MAX);
}

#[test]
#[should_panic(expected = "Timer deadline overflow")]
fn deadline_overflow() {
  NOW.set(u64::MAX);
  Clock::new().deadline_after(Duration::from_secs(1));
}

#[test]
fn alarm_disarms_only_after_expiry() {
  alarm::arm(10);
  alarm::handle_interrupt();
  assert!(ENABLED.get());
  NOW.set(10);
  alarm::handle_interrupt();
  assert!(!ENABLED.get());
  alarm::arm(12);
  alarm::cancel();
  assert!(!ENABLED.get());
}

#[test]
fn waits_service_watchdog_before_user_timeout() {
  let clock = Clock::new();
  FEED.set(Some(3));
  let mut wakeups = vec![];
  let result = wait_for_until(10, || {
    assert!(irq_is_masked());
    wakeups.push(counter());
    None::<()>
  });
  assert_eq!(result, None);
  assert_eq!(wakeups, [0, 3, 10]);
  assert!(!ENABLED.get());
  assert_eq!(wait_for_until(10, || Some(9)), Some(9));
  FEED.set(Some(15));
  assert_eq!(wait_for(|| (counter() == 15).then_some(42)), 42);
  clock.sleep(Duration::ZERO);
  assert_eq!(counter(), 15);
  clock.sleep(Duration::from_millis(4));
  assert_eq!(counter(), 19);
  STEP.set(1);
  clock.delay(Duration::from_millis(5));
  assert_eq!(NOW.get(), 25);
}

#[test]
fn critical_sections_restore_mask_after_nesting_and_unwind() {
  let mutex = IrqMutex::new(4);
  assert!(!irq_is_masked());
  with(|| {
    mutex.with(|v| {
      assert!(irq_is_masked());
      *v += 1;
    });
    assert!(irq_is_masked());
  });
  assert_eq!(mutex.with(|v| *v), 5);
  assert!(!irq_is_masked());
  assert!(std::panic::catch_unwind(|| with(assert_can_wait)).is_err());
  assert!(!irq_is_masked());
}

#[test]
fn static_cell_can_only_be_taken_once() {
  static CELL: StaticCell<u8> = StaticCell::new(7);
  // This test is the only caller and runs on one thread.
  unsafe {
    let x = CELL.take().unwrap();
    *x += 1;
    assert!(CELL.take().is_none());
    assert_eq!(*x, 8);
  }
}

#[cfg(feature = "qemu-virt")]
#[test]
fn cancelling_alarm_clears_pending_physical_timer_irq() {
  alarm::cancel();
  assert_eq!(crate::mmio::get(0x0800_0280), 1 << 30);
}
