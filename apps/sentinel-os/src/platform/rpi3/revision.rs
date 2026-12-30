//! Decode legacy board codes by lookup and new-style codes by field. PCB means printed
//! circuit board and SoC means system on chip.
//!
//! References
//! - [Raspberry Pi revision code formats](https://www.raspberrypi.com/documentation/computers/raspberry-pi.html#raspberry-pi-revision-codes)
//! - [Expected Pi 3B+ readings](../../../../../README.md#verify-hardware-information)

use sentinel_bitops::{BitField, BitOps};

const NEW_STYLE_INDEX: u32 = 23;
const MODEL: BitField = BitField::new(4, 8);
const PROCESSOR: BitField = BitField::new(12, 4);
const MANUFACTURER: BitField = BitField::new(16, 4);
const MEMORY: BitField = BitField::new(20, 3);
const PCB: BitField = BitField::new(0, 4);
const OLD_STYLE_CODE: BitField = BitField::new(0, 24);

#[derive(Debug, PartialEq, Eq)]
pub enum BoardRevision {
  New(NewRevision),
  Legacy(LegacyRevision),
  UnknownLegacy,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NewRevision {
  pub model: u8,
  pub processor: u8,
  pub manufacturer: u8,
  pub memory: u8,
  pub pcb: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LegacyRevision {
  pub model: u8,
  pub manufacturer: &'static str,
  pub ram_mib: Option<u16>,
  pub pcb: &'static str,
}

impl NewRevision {
  pub fn ram_mib(&self) -> Option<u32> {
    // Memory code 7 means "Other". The capacity is not encoded in the revision.
    (self.memory < 7).then(|| 256 << self.memory)
  }

  pub fn soc_name(&self) -> Option<&'static str> {
    match (self.processor, self.model) {
      (0, _) => Some("BCM2835"),
      (1, _) => Some("BCM2836"),
      (2, 0x0d | 0x0e) => Some("BCM2837B0"),
      (2, _) => Some("BCM2837"),
      (3, _) => Some("BCM2711"),
      (4, _) => Some("BCM2712"),
      _ => None,
    }
  }

  pub fn pcb_version(&self) -> Option<&'static str> {
    match (self.model, self.processor, self.pcb) {
      (0x0d, 2, 3) => Some("1.3"),
      _ => None,
    }
  }
}

const SONY_UK: &str = "Sony UK";
const EGOMAN: &str = "Egoman";
const EMBEST: &str = "Embest";
const QISDA: &str = "Qisda";

pub fn model_name(model: u8) -> Option<&'static str> {
  Some(match model {
    0x00 => "Raspberry Pi Model A",
    0x01 => "Raspberry Pi Model B",
    0x02 => "Raspberry Pi Model A+",
    0x03 => "Raspberry Pi Model B+",
    0x04 => "Raspberry Pi 2 Model B",
    0x05 => "Raspberry Pi Alpha prototype",
    0x06 => "Raspberry Pi Compute Module 1",
    0x08 => "Raspberry Pi 3 Model B",
    0x09 => "Raspberry Pi Zero",
    0x0a => "Raspberry Pi Compute Module 3",
    0x0c => "Raspberry Pi Zero W",
    0x0d => "Raspberry Pi 3 Model B+",
    0x0e => "Raspberry Pi 3 Model A+",
    0x0f | 0x16 => "Internal use only",
    0x10 => "Raspberry Pi Compute Module 3+",
    0x11 => "Raspberry Pi 4 Model B",
    0x12 => "Raspberry Pi Zero 2 W",
    0x13 => "Raspberry Pi 400",
    0x14 => "Raspberry Pi Compute Module 4",
    0x15 => "Raspberry Pi Compute Module 4S",
    0x17 => "Raspberry Pi 5",
    0x18 => "Raspberry Pi Compute Module 5",
    0x19 => "Raspberry Pi 500 / 500+",
    0x1a => "Raspberry Pi Compute Module 5 Lite",
    0x1b => "Raspberry Pi Compute Module 0",
    _ => return None,
  })
}

pub fn manufacturer_name(code: u8) -> Option<&'static str> {
  Some(match code {
    0 => SONY_UK,
    1 => EGOMAN,
    2 | 4 => EMBEST,
    3 => "Sony Japan",
    5 => "Stadium",
    _ => return None,
  })
}

pub fn decode_revision(raw: u32) -> BoardRevision {
  if raw.get_bit::<NEW_STYLE_INDEX>() {
    return BoardRevision::New(NewRevision {
      model: raw.get_field::<{ MODEL.offset }, { MODEL.width }>() as u8,
      processor: raw.get_field::<{ PROCESSOR.offset }, { PROCESSOR.width }>() as u8,
      manufacturer: raw.get_field::<{ MANUFACTURER.offset }, { MANUFACTURER.width }>() as u8,
      memory: raw.get_field::<{ MEMORY.offset }, { MEMORY.width }>() as u8,
      pcb: raw.get_field::<{ PCB.offset }, { PCB.width }>() as u8,
    });
  }

  // Older boards use a lookup table. High flag bits do not identify the board.
  let (model, manufacturer, ram_mib, pcb) =
    match raw.get_field::<{ OLD_STYLE_CODE.offset }, { OLD_STYLE_CODE.width }>() {
      0x0002 | 0x0003 => (0x01, EGOMAN, Some(256), "1.0"),
      0x0004 => (0x01, SONY_UK, Some(256), "2.0"),
      0x0005 => (0x01, QISDA, Some(256), "2.0"),
      0x0006 => (0x01, EGOMAN, Some(256), "2.0"),
      0x0007 => (0x00, EGOMAN, Some(256), "2.0"),
      0x0008 => (0x00, SONY_UK, Some(256), "2.0"),
      0x0009 => (0x00, QISDA, Some(256), "2.0"),
      0x000d | 0x000f => (0x01, EGOMAN, Some(512), "2.0"),
      0x000e => (0x01, SONY_UK, Some(512), "2.0"),
      0x0010 => (0x03, SONY_UK, Some(512), "1.2"),
      0x0011 => (0x06, SONY_UK, Some(512), "1.0"),
      0x0012 => (0x02, SONY_UK, Some(256), "1.1"),
      0x0013 => (0x03, EMBEST, Some(512), "1.2"),
      0x0014 => (0x06, EMBEST, Some(512), "1.0"),
      0x0015 => (0x02, EMBEST, None, "1.1"), // Shipped with either 256 or 512 MiB.
      _ => return BoardRevision::UnknownLegacy,
    };
  BoardRevision::Legacy(LegacyRevision {
    model,
    manufacturer,
    ram_mib,
    pcb,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn decodes_pi_3b_plus_with_high_flags_set() {
    let BoardRevision::New(revision) = decode_revision(0xe2a0_20d3) else {
      panic!("expected new-style revision");
    };
    assert_eq!(revision.pcb, 3);
    assert_eq!(revision.pcb_version(), Some("1.3"));
    assert_eq!(model_name(revision.model), Some("Raspberry Pi 3 Model B+"));
    assert_eq!(revision.soc_name(), Some("BCM2837B0"));
    assert_eq!(manufacturer_name(revision.manufacturer), Some("Sony UK"));
    assert_eq!(revision.ram_mib(), Some(1024));
  }

  #[test]
  fn decodes_legacy_code_and_preserves_ram_ambiguity() {
    let BoardRevision::Legacy(revision) = decode_revision(0x0100_0015) else {
      panic!("expected legacy revision");
    };
    assert_eq!(model_name(revision.model), Some("Raspberry Pi Model A+"));
    assert_eq!(revision.manufacturer, "Embest");
    assert_eq!(revision.pcb, "1.1");
    assert_eq!(revision.ram_mib, None);
    assert_eq!(decode_revision(0x000a), BoardRevision::UnknownLegacy);
  }

  #[test]
  fn preserves_unassigned_new_style_fields() {
    let BoardRevision::New(revision) = decode_revision(0x00ff_fffd) else {
      panic!("expected new-style revision");
    };
    assert_eq!(revision.model, 0xff);
    assert_eq!(revision.processor, 0xf);
    assert_eq!(revision.manufacturer, 0xf);
    assert_eq!(revision.memory, 7);
    assert_eq!(model_name(revision.model), None);
    assert_eq!(revision.soc_name(), None);
    assert_eq!(manufacturer_name(revision.manufacturer), None);
    assert_eq!(revision.ram_mib(), None);
  }
}
