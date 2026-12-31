//! Generic Interrupt Controller version 2 (GICv2). GICD denotes the distributor and GICC
//! the CPU interface. Private peripheral interrupts (PPIs) are local to a core. Shared
//! peripheral interrupts (SPIs) have programmable targets.
//!
//! References
//! - [Arm GICv2 IHI 0048B.b §4.1.2, distributor register map](https://documentation-service.arm.com/static/5f8ff196f86e16515cdbf969#page=75)
//! - [Arm GICv2 IHI 0048B.b §4.1.3, CPU interface register map](https://documentation-service.arm.com/static/5f8ff196f86e16515cdbf969#page=76)
//! - [Arm Generic Timer §3.7, EL1 physical timer interrupt ID](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf#page=12)
//! - [QEMU device addresses and interrupt assignments](https://github.com/qemu/qemu/blob/v9.2.0/hw/arm/virt.c#L159-L221)

use sentinel_bitops::{BitField, BitOps};

use crate::mmio::{read_volatile, write_volatile};

use crate::arch::aarch64::cpu::data_sync_barrier;

const IAR_INTERRUPT_ID: BitField = BitField::new(0, 10);
const TYPER_IT_LINES_NUMBER: BitField = BitField::new(0, 5);

const GICD_BASE: usize = 0x0800_0000;
const GICC_BASE: usize = 0x0801_0000;

pub const PHYSICAL_TIMER_IRQ: u32 = 30; // PPI 14
pub const UART_IRQ: u32 = 33; // SPI 1

const PPI_BASE: u32 = 16;
const SPI_BASE: u32 = 32;
const SPECIAL_ID_BASE: u32 = 1020;

// IS/IC pairs set and clear enable, pending and active bits. ICFGR selects
// trigger mode and ITARGETSR routes shared interrupts to CPU interfaces.
// CPENDSGIR clears pending software-generated interrupts (SGIs).
const GICD_CTLR: usize = 0x000;
const GICD_TYPER: usize = 0x004;
const GICD_ISENABLER: usize = 0x100;
const GICD_ICENABLER: usize = 0x180;
const GICD_ISPENDR: usize = 0x200;
const GICD_ICPENDR: usize = 0x280;
const GICD_ISACTIVER: usize = 0x300;
const GICD_ICACTIVER: usize = 0x380;
const GICD_IPRIORITYR: usize = 0x400;
const GICD_ITARGETSR: usize = 0x800;
const ICFGR_FIELD_WIDTH: u32 = 2;
const ICFGR_TRIGGER_INDEX: u32 = 1;
const ICFGR_IRQS_PER_REGISTER: u32 = u32::BITS / ICFGR_FIELD_WIDTH;
const GICD_ICFGR: usize = 0xC00;
const GICD_CPENDSGIR: usize = 0xF10;

// PMR masks priorities, BPR sets the binary point for preemption, RPR
// reports the running priority and HPPIR the highest-priority pending ID.
const GICC_CTLR: usize = 0x000;
const GICC_PMR: usize = 0x004;
const GICC_BPR: usize = 0x008;
const GICC_IAR: usize = 0x00C;
const GICC_EOIR: usize = 0x010;
const GICC_RPR: usize = 0x014;
const GICC_HPPIR: usize = 0x018;

// These addresses and register widths belong to the QEMU virt GICv2 memory-mapped I/O (MMIO) ranges.
#[inline]
fn read_dist(offset: usize) -> u32 {
  unsafe { read_volatile((GICD_BASE + offset) as *const u32) }
}

#[inline]
fn write_dist(offset: usize, value: u32) {
  unsafe {
    write_volatile((GICD_BASE + offset) as *mut u32, value);
  }
}

#[inline]
fn read_cpu(offset: usize) -> u32 {
  unsafe { read_volatile((GICC_BASE + offset) as *const u32) }
}

#[inline]
fn write_cpu(offset: usize, value: u32) {
  unsafe {
    write_volatile((GICC_BASE + offset) as *mut u32, value);
  }
}

pub fn enable_interrupt(id: u32) {
  write_peripheral_bit(GICD_ISENABLER, id);
}

pub fn clear_pending(id: u32) {
  write_peripheral_bit(GICD_ICPENDR, id);
  data_sync_barrier();
}

fn write_peripheral_bit(register: usize, id: u32) {
  assert!((PPI_BASE..SPECIAL_ID_BASE).contains(&id));
  let offset = (id / u32::BITS) as usize * size_of::<u32>();
  let bit = id % u32::BITS;
  write_dist(register + offset, u32::bit_mask_at(bit));
}

pub fn set_priority(id: u32, priority: u8) {
  assert!(id < SPECIAL_ID_BASE);
  let address = GICD_BASE + GICD_IPRIORITYR + id as usize;
  unsafe { write_volatile(address as *mut u8, priority) };
}

pub fn target_cpu0(id: u32) {
  assert!((SPI_BASE..SPECIAL_ID_BASE).contains(&id));
  let address = GICD_BASE + GICD_ITARGETSR + id as usize;
  unsafe { write_volatile(address as *mut u8, 1) };
}

/// Configures a peripheral interrupt while it is disabled. The GIC can
/// hardwire this field for some PPIs.
pub fn set_trigger(id: u32, edge_triggered: bool) {
  assert!((PPI_BASE..SPECIAL_ID_BASE).contains(&id));

  let offset = (id / ICFGR_IRQS_PER_REGISTER) as usize * size_of::<u32>();
  let trigger_bit = (id % ICFGR_IRQS_PER_REGISTER) * ICFGR_FIELD_WIDTH + ICFGR_TRIGGER_INDEX;

  let register = GICD_ICFGR + offset;

  let mut value = read_dist(register);
  let mask = u32::bit_mask_at(trigger_bit);
  value.write_mask(mask, if edge_triggered { mask } else { 0 });
  write_dist(register, value);
}

/// Keep the entire interrupt acknowledge register (IAR) value for the
/// end-of-interrupt register (EOIR). Dispatch uses only its interrupt ID.
pub struct AcknowledgedInterrupt {
  raw: u32,
}

pub struct InterruptDiagnostics {
  pub iar: u32,
  pub rpr: u32,
  pub hppir: u32,
  pub pmr: u32,
  pub bank: u32,
  pub enabled: u32,
  pub pending: u32,
  pub active: u32,
}

impl AcknowledgedInterrupt {
  pub fn id(&self) -> u32 {
    self
      .raw
      .get_field::<{ IAR_INTERRUPT_ID.offset }, { IAR_INTERRUPT_ID.width }>()
  }

  pub fn diagnostics(&self) -> InterruptDiagnostics {
    let bank = self.id() / 32;
    let offset = bank as usize * 4;

    InterruptDiagnostics {
      iar: self.raw,
      rpr: read_cpu(GICC_RPR),
      hppir: read_cpu(GICC_HPPIR),
      pmr: read_cpu(GICC_PMR),
      bank,
      enabled: read_dist(GICD_ISENABLER + offset),
      pending: read_dist(GICD_ISPENDR + offset),
      active: read_dist(GICD_ISACTIVER + offset),
    }
  }
}

pub fn acknowledge() -> Option<AcknowledgedInterrupt> {
  let interrupt = AcknowledgedInterrupt {
    raw: read_cpu(GICC_IAR),
  };
  (interrupt.id() < SPECIAL_ID_BASE).then_some(interrupt)
}

pub fn complete(interrupt: AcknowledgedInterrupt) {
  // Finish device servicing before dropping priority and deactivating.
  data_sync_barrier();
  write_cpu(GICC_EOIR, interrupt.raw);
  data_sync_barrier();
}

pub fn init() {
  // Disable interrupt forwarding during initialization.
  write_cpu(GICC_CTLR, 0);
  write_dist(GICD_CTLR, 0);
  data_sync_barrier();

  let typer = read_dist(GICD_TYPER);
  let register_count =
    typer.get_field::<{ TYPER_IT_LINES_NUMBER.offset }, { TYPER_IT_LINES_NUMBER.width }>() + 1;

  // Disable peripheral sources and reset pending and active state.
  for i in 0..register_count {
    let offset = i as usize * 4;

    write_dist(GICD_ICENABLER + offset, u32::MAX);
    write_dist(GICD_ICPENDR + offset, u32::MAX);
    write_dist(GICD_ICACTIVER + offset, u32::MAX);
  }

  for offset in (0..16).step_by(4) {
    write_dist(GICD_CPENDSGIR + offset, u32::MAX);
  }

  // Permit all implemented priority levels below 0xFF.
  write_cpu(GICC_PMR, 0xFF);

  // Configure interrupt priority grouping.
  write_cpu(GICC_BPR, 0);

  // virt runs without GIC security extensions. EOImode stays zero.
  write_dist(GICD_CTLR, 1);
  write_cpu(GICC_CTLR, 1);
  data_sync_barrier();
}
