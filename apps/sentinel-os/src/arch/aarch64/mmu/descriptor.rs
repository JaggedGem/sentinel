//! Encode stage 1 translation entries for 4 KiB pages and 2 MiB blocks. The lookup level
//! determines whether a valid entry points to another table or maps memory.
//!
//! References
//! - [Arm memory management, descriptor formats](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=17)

use sentinel_bitops::{BitField, BitOps, field_mask};

use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::mmu::{L2_BLOCK_SIZE, PA_SPACE_SIZE},
  memory::address::{MemoryAddress, PhysAddr},
};

const DESCRIPTOR_VALIDITY_INDEX: u32 = 0;

const DESCRIPTOR_TYPE_FIELD: BitField = BitField::new(0, 2);
const TABLE_DESCRIPTOR_TYPE: u64 = 0b11;
const BLOCK_DESCRIPTOR_TYPE: u64 = 0b01;
const PAGE_DESCRIPTOR_TYPE: u64 = 0b11;

// Physical address (PA) masks describe the hardware format. Constructors
// separately enforce the smaller physical address space selected by the kernel.
const TABLE_PA_MASK: u64 = field_mask!(u64, 12, 36);
const BLOCK_PA_MASK: u64 = field_mask!(u64, 21, 27);
const PAGE_PA_MASK: u64 = field_mask!(u64, 12, 36);

// AttrIndx selects an entry in the memory attribute indirection register
// (MAIR). Its slots must agree with the device and normal indices below.
// AP controls access permissions, SH shareability and AF the access flag.
const MEMORY_TYPE_FIELD: BitField = BitField::new(2, 3);
const DEVICE_MEMORY_TYPE: u64 = 0b000;
const NORMAL_MEMORY_TYPE: u64 = 0b001;

const MEMORY_AP_FIELD: BitField = BitField::new(6, 2);
const READONLY_MEMORY_AP: u64 = 0b10;
const READWRITE_MEMORY_AP: u64 = 0b00;

const MEMORY_SH_FIELD: BitField = BitField::new(8, 2);
const DEFAULT_MEMORY_SH: u64 = 0b11;

const MEMORY_AF_INDEX: u32 = 10;

const MEMORY_XN_FIELD: BitField = BitField::new(53, 2);
// Set both privileged and unprivileged execute-never (XN) bits.
const MEMORY_EXECUTE_NEVER: u64 = 0b11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorError {
  UnalignedAddress,
  OutsideAddressSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingAttributesError {
  InvalidMappingAttributes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationLevel {
  L1,
  L2,
  L3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorKind {
  Unsupported,
  Invalid,
  Table,
  Block,
  Page,
  Reserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryType {
  Normal,
  Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessPermission {
  ReadOnly,
  ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappingAttributes {
  memory_type: MemoryType,
  access_permission: AccessPermission,
  execute_never: bool,
}

impl MappingAttributes {
  /// Only read-only normal memory may be mapped executable.
  pub const fn new(
    memory_type: MemoryType,
    access_permission: AccessPermission,
    execute_never: bool,
  ) -> Result<Self, MappingAttributesError> {
    match (memory_type, access_permission, execute_never) {
      (MemoryType::Device, _, false) => Err(MappingAttributesError::InvalidMappingAttributes),
      (_, AccessPermission::ReadWrite, false) => {
        Err(MappingAttributesError::InvalidMappingAttributes)
      }
      _ => Ok(Self {
        memory_type,
        access_permission,
        execute_never,
      }),
    }
  }

  pub fn encode(&self) -> u64 {
    let mut mask = 0u64;

    let memory_type = match self.memory_type {
      MemoryType::Device => DEVICE_MEMORY_TYPE,
      MemoryType::Normal => NORMAL_MEMORY_TYPE,
    };
    mask.set_field::<{ MEMORY_TYPE_FIELD.offset }, { MEMORY_TYPE_FIELD.width }>(memory_type);

    let access_permission = match self.access_permission {
      AccessPermission::ReadOnly => READONLY_MEMORY_AP,
      AccessPermission::ReadWrite => READWRITE_MEMORY_AP,
    };
    mask.set_field::<{ MEMORY_AP_FIELD.offset }, { MEMORY_AP_FIELD.width }>(access_permission);

    mask.set_field::<{ MEMORY_SH_FIELD.offset }, { MEMORY_SH_FIELD.width }>(DEFAULT_MEMORY_SH);

    mask.set_bit::<MEMORY_AF_INDEX>();

    // leave XN bits cleared if the flag isn't set
    if self.execute_never {
      mask.set_field::<{ MEMORY_XN_FIELD.offset }, { MEMORY_XN_FIELD.width }>(MEMORY_EXECUTE_NEVER);
    }

    mask
  }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor(u64);

impl Descriptor {
  pub const fn invalid() -> Self {
    Self(0)
  }

  pub fn table(addr: PhysAddr) -> Result<Self, DescriptorError> {
    if !addr.is_aligned(PAGE_SIZE) {
      return Err(DescriptorError::UnalignedAddress);
    }

    let mut address = addr.addr();
    if address >= PA_SPACE_SIZE {
      return Err(DescriptorError::OutsideAddressSpace);
    }

    address.set_field::<{ DESCRIPTOR_TYPE_FIELD.offset }, { DESCRIPTOR_TYPE_FIELD.width }>(
      TABLE_DESCRIPTOR_TYPE,
    );
    Ok(Self(address))
  }

  pub fn l2_block(addr: PhysAddr, attributes: MappingAttributes) -> Result<Self, DescriptorError> {
    if !addr.is_aligned(L2_BLOCK_SIZE) {
      return Err(DescriptorError::UnalignedAddress);
    }

    let mut address = addr.addr();
    if address >= PA_SPACE_SIZE {
      return Err(DescriptorError::OutsideAddressSpace);
    }

    address.set_field::<{ DESCRIPTOR_TYPE_FIELD.offset }, { DESCRIPTOR_TYPE_FIELD.width }>(
      BLOCK_DESCRIPTOR_TYPE,
    );
    address.set_mask(attributes.encode());
    Ok(Self(address))
  }

  pub fn l3_page(addr: PhysAddr, attributes: MappingAttributes) -> Result<Self, DescriptorError> {
    if !addr.is_aligned(PAGE_SIZE) {
      return Err(DescriptorError::UnalignedAddress);
    }

    let mut address = addr.addr();
    if address >= PA_SPACE_SIZE {
      return Err(DescriptorError::OutsideAddressSpace);
    }

    address.set_field::<{ DESCRIPTOR_TYPE_FIELD.offset }, { DESCRIPTOR_TYPE_FIELD.width }>(
      PAGE_DESCRIPTOR_TYPE,
    );
    address.set_mask(attributes.encode());
    Ok(Self(address))
  }

  pub fn raw(self) -> u64 {
    self.0
  }

  /// Test the validity bit alone. Use kind to check the encoding at a given level.
  pub fn is_valid(self) -> bool {
    self.0.get_bit::<DESCRIPTOR_VALIDITY_INDEX>()
  }

  pub fn kind(self, level: TranslationLevel) -> DescriptorKind {
    let desc_type = self
      .0
      .get_field::<{ DESCRIPTOR_TYPE_FIELD.offset }, { DESCRIPTOR_TYPE_FIELD.width }>();

    match (desc_type, level) {
      (TABLE_DESCRIPTOR_TYPE, TranslationLevel::L1 | TranslationLevel::L2) => DescriptorKind::Table,
      (PAGE_DESCRIPTOR_TYPE, TranslationLevel::L3) => DescriptorKind::Page,
      (BLOCK_DESCRIPTOR_TYPE, TranslationLevel::L1) => DescriptorKind::Unsupported,
      (BLOCK_DESCRIPTOR_TYPE, TranslationLevel::L2) => DescriptorKind::Block,
      (BLOCK_DESCRIPTOR_TYPE, TranslationLevel::L3) => DescriptorKind::Reserved,
      _ => DescriptorKind::Invalid,
    }
  }

  pub fn table_address(self, level: TranslationLevel) -> Option<PhysAddr> {
    match self.kind(level) {
      DescriptorKind::Table => {
        let raw_phys = self.0.get_mask(TABLE_PA_MASK);
        Some(PhysAddr::new(raw_phys))
      }
      _ => None,
    }
  }

  pub fn output_address(self, level: TranslationLevel) -> Option<PhysAddr> {
    let raw_phys = match self.kind(level) {
      DescriptorKind::Block => self.0.get_mask(BLOCK_PA_MASK),
      DescriptorKind::Page => self.0.get_mask(PAGE_PA_MASK),
      _ => return None,
    };

    Some(PhysAddr::new(raw_phys))
  }
}
