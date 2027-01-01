use crate::{
  firmware::rpi_property::{PropertyError::*, request},
  machine::{
    BOARD,
    bcm2835_mailbox::{Mailbox, MailboxError, REPLY},
    mmio::TX,
  },
  platform::{hardware::*, memory::*},
  shell::hardware,
  time::Clock,
};
use pretty_assertions::assert_eq;

#[test]
fn property_request_layout_and_response() {
  let mut m = unsafe { Mailbox::new(0, 0, 0) };
  REPLY.set(|words| {
    assert_eq!(words, &[32, 0, 42, 8, 0, 7, 0, 0]);
    words[1] = 1 << 31;
    words[4] = 0x8000_0008;
    words[6] = 99;
    Ok(())
  });
  assert_eq!(
    request::<2>(&mut m, &Clock::new(), 42, &[7]).unwrap(),
    [7, 99]
  );
}

#[test]
fn invalid_requests_never_submit() {
  let mut m = unsafe { Mailbox::new(0, 0, 0) };
  let c = Clock::new();
  assert!(matches!(
    request::<1>(&mut m, &c, 0, &[]),
    Err(InvalidRequest)
  ));
  assert!(matches!(
    request::<59>(&mut m, &c, 1, &[]),
    Err(InvalidRequest)
  ));
  assert!(matches!(
    request::<1>(&mut m, &c, 1, &[0; 59]),
    Err(InvalidRequest)
  ));
}

#[test]
fn property_response_validation() {
  let mut m = unsafe { Mailbox::new(0, 0, 0) };
  let mut read = || request::<1>(&mut m, &Clock::new(), 1, &[]);
  REPLY.set(|_| Err(MailboxError::ResponseTimeout));
  assert_eq!(read().unwrap_err().to_string(), "firmware reply timed out");
  REPLY.set(|w| {
    w[1] = 0x8000_0001;
    Ok(())
  });
  assert!(matches!(read(), Err(Rejected)));
  REPLY.set(|w| {
    w[1] = 1 << 31;
    Ok(())
  });
  assert!(matches!(read(), Err(Unsupported)));
  REPLY.set(|w| {
    w[1] = 1 << 31;
    w[4] = 1 << 31;
    Ok(())
  });
  assert!(matches!(read(), Err(Unsupported)));
  for i in [0, 1, 2, 3, 4, 6] {
    thread_local!(static FIELD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    FIELD.set(i);
    REPLY.set(|w| {
      w[1] = 1 << 31;
      w[4] = 0x8000_0004;
      w[FIELD.get()] = if FIELD.get() == 4 { 0x8000_0003 } else { 99 };
      Ok(())
    });
    assert!(matches!(read(), Err(InvalidResponse)), "field {i}");
  }
}

fn reply(w: &mut [u32]) -> Result<(), MailboxError> {
  w[1] = 1 << 31;
  w[4] = (1 << 31) | w[3];
  match w[2] {
    0x10001 => w[5] = 7,
    0x10002 => w[5] = 0xa020d3,
    0x10004 => w[5..7].copy_from_slice(&[0x12345678, 0xabcdef01]),
    0x10005 => w[5..7].copy_from_slice(&[0, 0x30000000]),
    0x10006 => w[5..7].copy_from_slice(&[0x30000000, 0x1000000]),
    1 => w[5] = 0x123,
    0x30006 => {
      assert_eq!(w[5], 0);
      w[6] = (-125i32) as u32;
    }
    0x30046 => {
      assert_eq!(w[5], 0);
      w[5] = 0x90006;
    }
    0x30003 => w[6] = [0, 1_200_001, 0, 0x8000_0000, 999_999][w[5] as usize],
    tag => {
      assert_eq!(w[5], 3);
      match tag {
        0x30002 => w[6] = 1_200_000_000,
        0x30047 => w[6] = 0,
        0x30004 => w[5] = 5,
        0x30007 => w[6] = 600_000_000,
        _ => panic!("unexpected tag {tag:x}"),
      }
    }
  }
  Ok(())
}

#[test]
fn board_identity_and_ram_limits() {
  let _guard = BOARD.lock().unwrap();
  REPLY.set(reply);
  let c = Clock::new();
  let info = board_info(&c);
  assert_eq!(info.serial.unwrap(), 0xabcdef01_12345678);
  assert_eq!(info.firmware_model.unwrap(), 7);
  assert_eq!(info.firmware_revision.unwrap(), 0x123);
  assert_eq!(info.videocore_memory.unwrap().base, 0x30000000);
  assert_eq!(ram_region(&c).unwrap().size(), 0x30000000);
  hardware::print_board(&c);
  let out = String::from_utf8(TX.take()).unwrap();
  for s in [
    "Raspberry Pi 3 Model B+",
    "BCM2837B0",
    "0xabcdef0112345678",
    "768 MiB",
  ] {
    assert!(out.contains(s), "{out}");
  }
  REPLY.set(|w| {
    reply(w)?;
    w[6] = 0x40000000;
    Ok(())
  });
  assert!(matches!(ram_region(&c), Err(MemoryError::OutsideRamBounds)));
  REPLY.set(|w| {
    reply(w)?;
    w[6] = 0;
    Ok(())
  });
  assert!(matches!(ram_region(&c), Err(MemoryError::InvalidRegion(_))));
  REPLY.set(|_| Err(MailboxError::WriteTimeout));
  assert!(matches!(ram_region(&c), Err(MemoryError::Firmware(_))));
}

#[test]
fn sensors_preserve_independent_failures_and_history() {
  let _guard = BOARD.lock().unwrap();
  REPLY.set(reply);
  let c = Clock::new();
  let s = sensors(&c);
  assert_eq!(s.temperature_millicelsius.unwrap(), -125);
  assert_eq!(s.requested_clock_hz.unwrap(), 1_200_000_000);
  assert_eq!(s.min_clock_hz.unwrap(), 600_000_000);
  assert!(matches!(s.measured_clock_hz, Err(Unsupported)));
  assert!(matches!(s.max_clock_hz, Err(InvalidResponse)));
  assert_eq!(
    s.throttled
      .unwrap()
      .flags()
      .map(|(_, now, ever)| (now, ever)),
    [(false, true), (true, false), (true, false), (false, true)]
  );
  let voltages = s.voltages_microvolts.map(|(_, v)| v.ok());
  assert_eq!(voltages, [Some(1200001), None, None, Some(999999)]);
  hardware::print_sensors(&c);
  let out = String::from_utf8(TX.take()).unwrap();
  for s in [
    "-0.125 C",
    "1.200001 V",
    "600.000000 MHz",
    "unavailable (unsupported by firmware)",
    "Undervoltage: active no, has occurred yes",
  ] {
    assert!(out.contains(s), "{out}");
  }
}
