use crate::{
  drivers::{bcm2835_irq as irq, bcm2835_pm::*, bcm2836_irq as local, fifo::*, gic},
  machine::{mmio::*, timer},
  platform::pi_watchdog as wd,
  time::Clock,
};
use pretty_assertions::assert_eq;

#[test]
fn peripheral_banks_and_pending_registers() {
  let base = 0x3f00_b200;
  irq::init();
  assert_eq!(
    (
      get(base + 0x24),
      get(base + 0x1c),
      get(base + 0x20),
      get(base + 12)
    ),
    (255, u32::MAX, u32::MAX, 0)
  );
  for (id, offset, mask) in [
    (0, 0, 1),
    (31, 0, 1 << 31),
    (32, 4, 1),
    (57, 4, 1 << 25),
    (63, 4, 1 << 31),
  ] {
    irq::enable_interrupt(id);
    irq::disable_interrupt(id);
    assert_eq!(get(base + 0x10 + offset), mask);
    assert_eq!(get(base + 0x1c + offset), mask);
  }
  set(base, 1);
  set(base + 4, 2);
  set(base + 8, 3);
  assert_eq!(
    (
      irq::basic_pending(),
      irq::pending_bank_1(),
      irq::pending_bank_2()
    ),
    (1, 2, 3)
  );
  assert!(std::panic::catch_unwind(|| irq::enable_interrupt(64)).is_err());
}

#[test]
fn local_irq_routing_preserves_unrelated_bits() {
  let base = 0x4000_0000;
  set(base + 0x34, u32::MAX);
  local::init();
  assert_eq!(get(base + 0x34), 0xcfff_ffff);
  for i in 0..4 {
    assert_eq!(get(base + 0xc0 + 4 * i), u32::MAX);
  }
  set(base + 0x40, 0x21);
  set(base + 12, 0xff);
  local::enable_physical_timer_irq();
  local::route_gpu_irq_to_core0();
  assert_eq!((get(base + 0x40), get(base + 12)), (3, 0xfc));
  for (bits, physical, gpu) in [
    (0x20, false, false),
    (2, true, false),
    (256, false, true),
    (258, true, true),
  ] {
    set(base + 0x60, bits);
    let sources = local::pending_sources();
    assert_eq!(
      (
        local::physical_timer_pending(sources),
        local::gpu_irq_pending(sources)
      ),
      (physical, gpu)
    );
  }
}

#[test]
fn gic_initialization_priority_target_and_trigger() {
  let d = 0x0800_0000;
  set(d + 4, 1);
  gic::init();
  for offset in [0x180, 0x184, 0x280, 0x284, 0x380, 0x384, 0xf10, 0xf1c] {
    assert_eq!(get(d + offset), u32::MAX);
  }
  assert_eq!((get(d), get(d + 0x10000), get(d + 0x10004)), (1, 1, 255));
  gic::enable_interrupt(33);
  gic::clear_pending(30);
  gic::set_priority(33, 128);
  gic::target_cpu0(33);
  assert_eq!(
    (
      get(d + 0x104),
      get(d + 0x280),
      get(d + 0x421),
      get(d + 0x821)
    ),
    (2, 1 << 30, 128, 1)
  );
  set(d + 0xc08, 1);
  gic::set_trigger(33, true);
  assert_eq!(get(d + 0xc08), 9);
  gic::set_trigger(33, false);
  assert_eq!(get(d + 0xc08), 1);
  for id in [15, 1020] {
    assert!(std::panic::catch_unwind(|| gic::enable_interrupt(id)).is_err());
  }
  assert!(std::panic::catch_unwind(|| gic::target_cpu0(31)).is_err());
}

#[test]
fn gic_completion_preserves_acknowledgement_token() {
  let c = 0x0801_0000;
  for id in 1020..=1023 {
    set(c + 12, id);
    assert!(gic::acknowledge().is_none());
  }
  set(c + 12, 0x821);
  for (offset, n) in [(4, 1), (20, 2), (24, 3)] {
    set(c + offset, n);
  }
  for (offset, n) in [(0x104, 4), (0x204, 5), (0x304, 6)] {
    set(0x0800_0000 + offset, n);
  }
  let ack = gic::acknowledge().unwrap();
  assert_eq!(ack.id(), 33);
  let d = ack.diagnostics();
  assert_eq!(
    (
      d.iar, d.bank, d.pmr, d.rpr, d.hppir, d.enabled, d.pending, d.active
    ),
    (0x821, 1, 1, 2, 3, 4, 5, 6)
  );
  gic::complete(ack);
  assert_eq!(get(c + 16), 0x821);
}

#[test]
fn watchdog_limits_register_password_and_firmware_halt() {
  assert!(matches!(
    Watchdog::new(0),
    Err(WatchdogError::TimeoutTooShort)
  ));
  assert!(Watchdog::new(15999).is_ok());
  for n in [16000, u32::MAX] {
    assert!(matches!(
      Watchdog::new(n),
      Err(WatchdogError::TimeoutTooLong)
    ));
  }
  let mut w = Watchdog::new(1000).unwrap();
  set(0x3f10_001c, 0x11);
  w.enable();
  assert_eq!(get(0x3f10_001c), 0x5a00_0021);
  assert_eq!(get(0x3f10_0024), 0x5a01_0000);
  assert_eq!(w.remaining_millis(), Some(1000));
  assert!(w.set_timeout(0).is_err());
  assert_eq!(w.timeout_millis(), 1000);
  w.disable();
  assert_eq!(w.remaining_millis(), None);
  set(0x3f10_0020, 2);
  w.request_firmware_halt();
  assert_eq!(get(0x3f10_0020), 0x5a00_0557);
}

#[test]
fn watchdog_lifecycle() {
  use wd::WatchdogStatus::*;
  assert!(matches!(wd::status(), Uninitialized));
  set(0x3f10_001c, 0);
  wd::init(&Clock::new());
  assert!(matches!(
    wd::status(),
    Enabled {
      timeout_millis: 10000,
      remaining_millis: 10000,
      next_feed_in_ticks: 1000
    }
  ));
  timer::NOW.set(999);
  wd::service();
  assert_eq!(wd::next_feed_deadline(), Some(1000));
  timer::NOW.set(1000);
  wd::service();
  assert_eq!(wd::next_feed_deadline(), Some(2000));
  timer::NOW.set(1500);
  wd::feed();
  assert_eq!(wd::next_feed_deadline(), Some(2500));
  assert_eq!(wd::set_timeout(4999), Err(WatchdogError::TimeoutTooShort));
  assert_eq!(wd::set_timeout(16000), Err(WatchdogError::TimeoutTooLong));
  wd::set_timeout(5000).unwrap();
  assert!(matches!(
    wd::status(),
    Enabled {
      remaining_millis: 5000,
      ..
    }
  ));
  wd::disable();
  wd::disable();
  wd::set_timeout(6000).unwrap();
  wd::feed();
  assert_eq!(wd::next_feed_deadline(), None);
  assert!(matches!(
    wd::status(),
    Disabled {
      timeout_millis: 6000
    }
  ));
  wd::enable();
  wd::enable();
  assert_eq!(wd::next_feed_deadline(), Some(2500));
}

#[test]
fn mailbox_rejects_invalid_buffers_before_io() {
  // No hardware accesses are possible through the simulated register backend.
  let mut m = unsafe { Mailbox::new(0, 0, 0) };
  let clock = Clock::new();
  for (channel, len) in [(16, 1), (8, 0), (8, 65)] {
    assert_eq!(
      m.exchange(&clock, channel, &mut [0; 65][..len]),
      Err(MailboxError::InvalidMessage)
    );
  }
  assert_eq!(
    m.exchange(&clock, 8, &mut [0]),
    Err(MailboxError::BufferOutsideRam)
  );
}

#[test]
fn mailbox_retains_ownership_until_exact_reply() {
  let mut m = unsafe { Mailbox::new(0, 0xc000_0000, usize::MAX) };
  let clock = Clock::new();
  timer::STEP.set(1);
  set(0x38, 1 << 31);
  let mut words = [7, 8, 9];
  assert_eq!(
    m.exchange(&clock, 8, &mut words),
    Err(MailboxError::WriteTimeout)
  );
  set(0x38, 0);
  set(0x18, 1 << 30);
  assert_eq!(
    m.exchange(&clock, 8, &mut words),
    Err(MailboxError::ResponseTimeout)
  );
  let token = get(0x20);
  assert_eq!(token & 0xc000_000f, 0xc000_0008);
  set(0x18, 0);
  set(0, token ^ 1);
  assert_eq!(
    m.exchange(&clock, 8, &mut words),
    Err(MailboxError::PreviousResponsePending)
  );
  set(0, token);
  m.exchange(&clock, 8, &mut words).unwrap();
  assert_eq!(words, [7, 8, 9]);
}
