//! Query board identity and sensor readings independently so a missing firmware tag only
//! affects its own result.
//!
//! References
//! - [Board identity and memory](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#hardware)
//! - [Clock rate tags](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#clocks)
//! - [Voltage and temperature](https://github.com/raspberrypi/firmware/wiki/Mailbox-property-interface#voltage)

use sentinel_bitops::{BitField, BitOps};

use super::{
  VIDEOCORE_RAM_ALIAS,
  mmio::{MAILBOX_BASE, PERIPHERAL_BASE},
  revision::{BoardRevision, decode_revision},
};
use crate::{
  drivers::bcm2835_mailbox::Mailbox,
  firmware::rpi_property::{self, PropertyError},
  sync::critical_section::IrqMutex,
  time::Clock,
};

// Only CPU 0 runs the shell. Masking local IRQs gives it exclusive ownership
// without load-exclusive/store-exclusive instructions, which can fault on the
// Cortex-A53 with the kernel's MMU-off memory attributes.
// SAFETY: The static is the sole mailbox owner and lives at an identity-mapped
// address in low RAM for the lifetime of the kernel.
static MAILBOX: IrqMutex<Mailbox> =
  IrqMutex::new(unsafe { Mailbox::new(MAILBOX_BASE, VIDEOCORE_RAM_ALIAS, PERIPHERAL_BASE) });

const SERIAL_HIGH_WORD: BitField = BitField::new(32, 32);
const THROTTLE_HISTORY_OFFSET: u32 = 16;

const GET_FIRMWARE_REVISION: u32 = 0x0000_0001;
const GET_BOARD_MODEL: u32 = 0x0001_0001;
const GET_BOARD_REVISION: u32 = 0x0001_0002;
const GET_BOARD_SERIAL: u32 = 0x0001_0004;
const GET_ARM_MEMORY: u32 = 0x0001_0005;
// VC is VideoCore, the graphics processor sharing system memory with Arm.
const GET_VC_MEMORY: u32 = 0x0001_0006;

const GET_CLOCK_RATE: u32 = 0x0003_0002;
const GET_VOLTAGE: u32 = 0x0003_0003;
const GET_MAX_CLOCK_RATE: u32 = 0x0003_0004;
const GET_TEMPERATURE: u32 = 0x0003_0006;
const GET_MIN_CLOCK_RATE: u32 = 0x0003_0007;
const GET_THROTTLED: u32 = 0x0003_0046;
const GET_CLOCK_RATE_MEASURED: u32 = 0x0003_0047;
const ARM_CLOCK_ID: u32 = 3;
// Sensor zero measures the system on chip (SoC).
const SOC_TEMPERATURE_ID: u32 = 0;

pub struct MemoryInfo {
  pub base: u32,
  pub size_bytes: u32,
}

pub struct BoardInfo {
  pub firmware_model: Result<u32, PropertyError>,
  pub revision: Result<(u32, BoardRevision), PropertyError>,
  pub serial: Result<u64, PropertyError>,
  pub arm_memory: Result<MemoryInfo, PropertyError>,
  pub videocore_memory: Result<MemoryInfo, PropertyError>,
  pub firmware_revision: Result<u32, PropertyError>,
}

pub fn board_info(clock: &Clock) -> BoardInfo {
  BoardInfo {
    firmware_model: property_word(clock, GET_BOARD_MODEL, &[]),
    revision: property_word(clock, GET_BOARD_REVISION, &[]).map(|raw| (raw, decode_revision(raw))),
    serial: property(clock, GET_BOARD_SERIAL, &[]).map(|[low, high]| {
      let mut serial = u64::from(low);
      serial.set_field::<{ SERIAL_HIGH_WORD.offset }, { SERIAL_HIGH_WORD.width }>(u64::from(high));
      serial
    }),
    arm_memory: memory_region(clock, GET_ARM_MEMORY),
    videocore_memory: memory_region(clock, GET_VC_MEMORY),
    firmware_revision: property_word(clock, GET_FIRMWARE_REVISION, &[]),
  }
}

fn memory_region(clock: &Clock, tag: u32) -> Result<MemoryInfo, PropertyError> {
  property(clock, tag, &[]).map(|[base, size_bytes]| MemoryInfo { base, size_bytes })
}

pub struct ThrottleStatus(pub u32);

impl ThrottleStatus {
  /// Each tuple gives the condition, its current state and whether it has occurred since boot.
  pub fn flags(&self) -> [(&'static str, bool, bool); 4] {
    [
      (0, "Undervoltage"),
      (1, "ARM frequency capped"),
      (2, "Throttling"),
      (3, "Soft temperature limit"),
    ]
    .map(|(bit, name)| {
      (
        name,
        self.0.has_any(u32::bit_mask_at(bit)),
        self
          .0
          .has_any(u32::bit_mask_at(bit + THROTTLE_HISTORY_OFFSET)),
      )
    })
  }
}

pub struct Sensors {
  pub temperature_millicelsius: Result<i32, PropertyError>,
  pub requested_clock_hz: Result<u32, PropertyError>,
  pub measured_clock_hz: Result<u32, PropertyError>,
  pub min_clock_hz: Result<u32, PropertyError>,
  pub max_clock_hz: Result<u32, PropertyError>,
  pub throttled: Result<ThrottleStatus, PropertyError>,
  pub voltages_microvolts: [(&'static str, Result<u32, PropertyError>); 4],
}

pub fn sensors(clock: &Clock) -> Sensors {
  Sensors {
    temperature_millicelsius: indexed_property(clock, GET_TEMPERATURE, SOC_TEMPERATURE_ID)
      .map(|value| value as i32),
    requested_clock_hz: arm_clock(clock, GET_CLOCK_RATE),
    measured_clock_hz: arm_clock(clock, GET_CLOCK_RATE_MEASURED),
    min_clock_hz: arm_clock(clock, GET_MIN_CLOCK_RATE),
    max_clock_hz: arm_clock(clock, GET_MAX_CLOCK_RATE),
    // A zero request mask leaves firmware's historical flags intact.
    throttled: property_word(clock, GET_THROTTLED, &[0]).map(ThrottleStatus),
    voltages_microvolts: [(1, "Core"), (2, "SDRAM C"), (3, "SDRAM P"), (4, "SDRAM I")].map(
      |(id, label)| {
        let voltage = indexed_property(clock, GET_VOLTAGE, id).and_then(|value| match value {
          0 | 0x8000_0000 => Err(PropertyError::Unsupported),
          _ => Ok(value),
        });
        (label, voltage)
      },
    ),
  }
}

fn arm_clock(clock: &Clock, tag: u32) -> Result<u32, PropertyError> {
  match indexed_property(clock, tag, ARM_CLOCK_ID)? {
    0 => Err(PropertyError::Unsupported),
    rate => Ok(rate),
  }
}

fn indexed_property(clock: &Clock, tag: u32, id: u32) -> Result<u32, PropertyError> {
  let [response_id, value] = property(clock, tag, &[id])?;
  if response_id != id {
    return Err(PropertyError::InvalidResponse);
  }
  Ok(value)
}

fn property_word(clock: &Clock, tag: u32, input: &[u32]) -> Result<u32, PropertyError> {
  property(clock, tag, input).map(|[value]| value)
}

fn property<const N: usize>(
  clock: &Clock,
  tag: u32,
  input: &[u32],
) -> Result<[u32; N], PropertyError> {
  MAILBOX.with(|mailbox| rpi_property::request(mailbox, clock, tag, input))
}

pub fn get_arm_memory(clock: &Clock) -> Result<MemoryInfo, PropertyError> {
  memory_region(clock, GET_ARM_MEMORY)
}
