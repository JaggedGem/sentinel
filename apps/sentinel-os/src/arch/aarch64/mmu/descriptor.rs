#![allow(dead_code)]

use sentinel_bitops::BitOps;

use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::mmu::PA_SPACE_SIZE,
  memory::address::{MemoryAddress, PhysAddr},
};

const TABLE_DESCRIPTOR_TYPE: u64 = 0b11;

const BLOCK_DESCRIPTOR_TYPE: u64 = 0b01;
const L2_BLOCK_SIZE: usize = 1 << 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorError {
  UnalignedAddress,
  OutsideAddressSpace,
}

pub enum TranslationLevel {
  L1,
  L2,
  L3,
}

pub enum DescriptorKind {
  Invalid,
  Table,
  Block,
  Page,
  Reserved,
}

pub enum MemoryType {
  Normal,
  Device,
}

pub enum AccessPermission {
  ReadOnly,
  ReadWrite,
}

pub struct MappingAttributes {
  pub memory_type: MemoryType,
  pub access_permission: AccessPermission,
  pub execute_never: bool,
}

impl MappingAttributes {
  pub fn encode(&self) -> u64 {
    let mut mask = 0u64;
    mask.write_bit::<2>(matches!(self.memory_type, MemoryType::Normal));
    mask.write_bit::<7>(matches!(self.access_permission, AccessPermission::ReadOnly));
    mask.set_field::<8, 2>(0b11);
    mask.set_bit::<10>();
    mask.write_bit::<53>(self.execute_never);
    mask.write_bit::<54>(self.execute_never);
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

    address.set_field::<0, 2>(TABLE_DESCRIPTOR_TYPE);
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

    address.set_field::<0, 2>(BLOCK_DESCRIPTOR_TYPE);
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

    address.set_field::<0, 2>(TABLE_DESCRIPTOR_TYPE);
    address.set_mask(attributes.encode());
    Ok(Self(address))
  }

  pub fn raw(self) -> u64 {
    self.0
  }

  pub fn is_valid(self) -> bool {
    self.0.get_bit::<0>()
  }

  pub fn kind(self, level: TranslationLevel) -> DescriptorKind {
    let desc_type = self.0.get_field::<0, 2>();

    match (desc_type, level) {
      (BLOCK_DESCRIPTOR_TYPE, TranslationLevel::L1 | TranslationLevel::L2) => DescriptorKind::Block,
      (BLOCK_DESCRIPTOR_TYPE, TranslationLevel::L3) => DescriptorKind::Reserved,
      (TABLE_DESCRIPTOR_TYPE, TranslationLevel::L1 | TranslationLevel::L2) => DescriptorKind::Table,
      (TABLE_DESCRIPTOR_TYPE, TranslationLevel::L3) => DescriptorKind::Page,
      _ => DescriptorKind::Invalid,
    }
  }

  pub fn table_address(self, level: TranslationLevel) -> Option<PhysAddr> {
    if !matches!(self.kind(level), DescriptorKind::Table) {
      return None;
    }

    let mut address = self.0;
    address.clear_field::<0, 2>();
    Some(PhysAddr::new(address))
  }

  // pub fn output_address(self, level: TranslationLevel) -> Option<PhysAddr> {
  // match self.kind(level) {
  //   DescriptorKind::Block => {}
  // }
  // }
}
