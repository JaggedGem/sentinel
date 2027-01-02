use crate::platform::revision::*;
use pretty_assertions::assert_eq;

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

#[test]
fn revision_families_and_memory_codes() {
  for (code, soc) in ["BCM2835", "BCM2836", "BCM2837", "BCM2711", "BCM2712"]
    .into_iter()
    .enumerate()
  {
    let BoardRevision::New(rev) = decode_revision(0x800000 | (code as u32) << 12) else {
      panic!()
    };
    assert_eq!(rev.soc_name(), Some(soc));
    assert_eq!(rev.pcb_version(), None);
  }
  for (code, mib) in [256, 512, 1024, 2048, 4096, 8192, 16384]
    .into_iter()
    .enumerate()
  {
    let BoardRevision::New(rev) = decode_revision(0x800000 | (code as u32) << 20) else {
      panic!()
    };
    assert_eq!(rev.ram_mib(), Some(mib));
  }
  for (code, vendor) in [
    "Sony UK",
    "Egoman",
    "Embest",
    "Sony Japan",
    "Embest",
    "Stadium",
  ]
  .into_iter()
  .enumerate()
  {
    assert_eq!(manufacturer_name(code as u8), Some(vendor));
  }
}
