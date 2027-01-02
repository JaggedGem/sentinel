use crate::cpuid::*;
use pretty_assertions::assert_eq;

#[test]
fn decodes_cortex_a53_midr() {
  let midr = parse_midr(0x410f_d034);
  assert_eq!(midr.implementer, 0x41);
  assert_eq!(midr.processor_name(), "Cortex-A53");
  assert_eq!(midr.part_number, 0xd03);
  assert_eq!((midr.variant, midr.revision), (0, 4));
  assert_eq!(midr.architecture, 0xf);
}

#[test]
fn skips_flags_when_decoding_affinity() {
  assert_eq!(parse_mpidr(0x12_c134_5678), [0x12, 0x34, 0x56, 0x78]);
}

#[test]
fn decodes_fp_and_simd_levels() {
  assert_eq!(parse_pfr0(0), (FpSupport::Present, FpSupport::Present));
  assert_eq!(
    parse_pfr0(0x1f_0000),
    (FpSupport::Absent, FpSupport::FullFp16)
  );
  assert_eq!(
    parse_pfr0(0x22_0000),
    (FpSupport::Reserved(2), FpSupport::Reserved(2))
  );
}

#[test]
fn distinguishes_granule_encodings_and_reserved_values() {
  let cortex_a53 = parse_mmfr0(2);
  assert_eq!(cortex_a53.physical_address_bits, Some(40));
  assert_eq!(
    cortex_a53.stage1_granules,
    [(4, Some(true)), (16, Some(false)), (64, Some(true))]
  );

  let lpa2 = parse_mmfr0(0x1f20_0006);
  assert_eq!(lpa2.physical_address_bits, Some(52));
  assert_eq!(
    lpa2.stage1_granules,
    [(4, Some(true)), (16, Some(true)), (64, Some(false))]
  );
  assert_eq!(parse_mmfr0(0x2300_000f).physical_address_bits, None);
  assert_eq!(parse_mmfr0(0x2300_000f).stage1_granules[0], (4, None));
}

#[test]
fn decodes_base_and_extended_crypto() {
  let base = parse_isar0_crypto(0x1110);
  assert_eq!(
    base.map(|(_, supported)| supported),
    [true, false, true, true, false, false, false, false]
  );
  assert!(
    parse_isar0_crypto(0x111_0000_2120)
      .iter()
      .all(|(_, supported)| *supported)
  );
  assert!(
    parse_isar0_crypto(u64::MAX)
      .iter()
      .all(|(_, supported)| !supported)
  );
}

#[test]
fn processor_names_depend_on_implementer() {
  for (raw, vendor, part) in [
    (0x410f_d034, "ARM", "Cortex-A53"),
    (0x420f_d034, "Broadcom", "Unknown"),
    (0x410f_d410, "ARM", "Cortex-A78"),
    (0, "Unknown", "Unknown"),
  ] {
    let id = parse_midr(raw);
    assert_eq!((id.implementer_name(), id.processor_name()), (vendor, part));
    assert_eq!(
      id.architecture_name(),
      if raw == 0 {
        "Unknown or reserved"
      } else {
        "CPUID scheme"
      }
    );
  }
  for (n, bits) in [32, 36, 40, 42, 44, 48, 52, 56].into_iter().enumerate() {
    assert_eq!(parse_mmfr0(n as u64).physical_address_bits, Some(bits));
  }
}

#[test]
fn exception_vectors_and_syndrome_fields() {
  use crate::aarch64::context::{ExceptionContext, ExceptionKind::*, ExceptionSource::*};
  let mut ctx = ExceptionContext {
    registers: [0; 31],
    vector: 0,
    esr: 0,
    elr: 0,
    spsr: 0,
    far: 0,
  };
  for (group, source) in [CurrentElSp0, CurrentElSpx, LowerElAArch64, LowerElAArch32]
    .into_iter()
    .enumerate()
  {
    for (slot, kind) in [Synchronous, Irq, Fiq, SError].into_iter().enumerate() {
      ctx.vector = (4 * group + slot) as u64;
      assert_eq!((ctx.kind(), ctx.source()), (kind, source));
    }
  }
  for (ec, name) in [
    (0, "Unknown reason"),
    (1, "Trapped WFI/WFE"),
    (0x15, "Supervisor call"),
    (0x18, "Trapped system register access"),
    (0x20, "Instruction abort from lower EL"),
    (0x21, "Instruction abort from current EL"),
    (0x22, "PC alignment fault"),
    (0x24, "Data abort from lower EL"),
    (0x25, "Data abort from current EL"),
    (0x26, "SP alignment fault"),
    (0x2f, "SError"),
    (0x3c, "Breakpoint instruction"),
    (63, "Unhandled exception class"),
  ] {
    ctx.esr = (u64::from(ec) << 26) | 0x03ff_ffff;
    assert_eq!((ctx.ec(), ctx.iss()), (ec, 0x1ff_ffff));
    assert_eq!(ctx.exception_class().to_string(), name);
  }
}

#[test]
fn clidr_decodes_three_bits_per_level_from_l1_to_l7() {
  use CacheType::*;

  assert_eq!(
    parse_clidr(0b100_101_000_011_010_001_100),
    [
      Some(UnifiedInsAndData),
      Some(InstructionOnly),
      Some(DataOnly),
      Some(SeparateInsAndData),
      Some(NoCache),
      None,
      Some(UnifiedInsAndData),
    ]
  );
  assert_eq!(parse_clidr(0b111_110)[..2], [None, None]);
}
