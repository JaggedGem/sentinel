use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::mmu::{
    L2_BLOCK_SIZE, PA_SPACE_SIZE, VA_SPACE_SIZE,
    address::{TranslationAddress, TranslationAddressError},
    descriptor::{
      Descriptor, DescriptorError, DescriptorKind, MappingAttributes, TranslationLevel,
    },
    pool::{PoolError, TableHandle, TranslationTablePool},
  },
  memory::{
    address::{MemoryAddress, PhysAddr, VirtAddr},
    region::MemoryRegion,
  },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
  dead_code,
  reason = "Reports software translation failures in MMU tests"
)]
pub enum TranslationError {
  OutsideAddressSpace,
  UnmappedAddress,
  AddressOverflow,
}

impl From<TranslationAddressError> for TranslationError {
  fn from(value: TranslationAddressError) -> Self {
    match value {
      TranslationAddressError::OutsideAddressSpace => Self::OutsideAddressSpace,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingError {
  InvalidParentHandle,
  Pool(PoolError),
  MappingConflict,
  InvalidTranslationLevel,
  OutsideAddressSpace,
  UnalignedAddress,
  EntryAlreadyValid,
  InvalidMappingRange,
}

impl From<PoolError> for MappingError {
  fn from(value: PoolError) -> Self {
    Self::Pool(value)
  }
}

impl From<TranslationAddressError> for MappingError {
  fn from(value: TranslationAddressError) -> Self {
    match value {
      TranslationAddressError::OutsideAddressSpace => Self::OutsideAddressSpace,
    }
  }
}

impl From<DescriptorError> for MappingError {
  fn from(value: DescriptorError) -> Self {
    match value {
      DescriptorError::OutsideAddressSpace => Self::OutsideAddressSpace,
      DescriptorError::UnalignedAddress => Self::UnalignedAddress,
    }
  }
}

pub struct TranslationMapper<'a, const N: usize> {
  pool: &'a mut TranslationTablePool<N>,
  root: TableHandle,
}

impl<'a, const N: usize> TranslationMapper<'a, N> {
  pub fn new(pool: &'a mut TranslationTablePool<N>, root: TableHandle) -> Self {
    Self { pool, root }
  }

  fn get_or_create_child(
    &mut self,
    parent: TableHandle,
    index: usize,
    level: TranslationLevel,
  ) -> Result<TableHandle, MappingError> {
    if !matches!(level, TranslationLevel::L1 | TranslationLevel::L2) {
      return Err(MappingError::InvalidTranslationLevel);
    }

    let parent_desc = self
      .pool
      .get(parent)
      .ok_or(MappingError::InvalidParentHandle)?
      .get(index);

    let handle = match parent_desc.kind(level) {
      DescriptorKind::Table => self
        .pool
        .handle_from_phys_addr(
          parent_desc
            .table_address(level)
            .expect("Table descriptor must contain a table address"),
        )
        .expect("Child table must belong to the translation table pool"),
      DescriptorKind::Invalid => {
        let child = self.pool.allocate()?;
        let child_addr = self
          .pool
          .phys_addr(child)
          .expect("Newly allocated child must have a physical address");

        let child_desc = Descriptor::table(child_addr)
          .expect("Pool must provide valid translation table addresses");

        self
          .pool
          .get_mut(parent)
          .expect("Previously validated parent handle must remain valid")
          .set(index, child_desc)
          .expect("Parent descriptor must still be invalid");

        child
      }
      _ => return Err(MappingError::MappingConflict),
    };

    Ok(handle)
  }

  pub fn map_page(
    &mut self,
    virt_addr: VirtAddr,
    phys_addr: PhysAddr,
    attributes: MappingAttributes,
  ) -> Result<(), MappingError> {
    // checks whether the physical address is inside the configured address space's bounds
    // it also checks for proper alignment
    let desc = Descriptor::l3_page(phys_addr, attributes)?;
    // checks whether the virtual address is inside the configured address space's bounds
    let translation_addr = TranslationAddress::new(virt_addr)?;

    if !virt_addr.is_aligned(PAGE_SIZE) {
      return Err(MappingError::UnalignedAddress);
    }

    let l2_table =
      self.get_or_create_child(self.root, translation_addr.l1_index(), TranslationLevel::L1)?;

    let l3_table =
      self.get_or_create_child(l2_table, translation_addr.l2_index(), TranslationLevel::L2)?;

    let table = self
      .pool
      .get_mut(l3_table)
      .expect("Newly allocated child must exist in the pool");

    // only failure path for the function is when the entry
    // requested to be set is already valid
    table
      .set(translation_addr.l3_index(), desc)
      .map_err(|_| MappingError::EntryAlreadyValid)
  }

  pub fn map_block(
    &mut self,
    virt_addr: VirtAddr,
    phys_addr: PhysAddr,
    attributes: MappingAttributes,
  ) -> Result<(), MappingError> {
    // checks whether the physical address is inside the configured address space's bounds
    // it also checks for proper alignment
    let desc = Descriptor::l2_block(phys_addr, attributes)?;
    // checks whether the virtual address is inside the configured address space's bounds
    let translation_addr = TranslationAddress::new(virt_addr)?;

    if !virt_addr.is_aligned(L2_BLOCK_SIZE) {
      return Err(MappingError::UnalignedAddress);
    }

    let l2_table =
      self.get_or_create_child(self.root, translation_addr.l1_index(), TranslationLevel::L1)?;

    let table = self
      .pool
      .get_mut(l2_table)
      .expect("Newly allocated child must exist in the pool");

    // only failure path for the function is when the entry
    // requested to be set is already valid
    table
      .set(translation_addr.l2_index(), desc)
      .map_err(|_| MappingError::EntryAlreadyValid)
  }

  /// Maps a range using 2 MiB blocks and 4 KiB pages.
  ///
  /// On failure, mappings created before the error
  /// may remain in the translation hierarchy.
  pub fn map_range(
    &mut self,
    virt_start: VirtAddr,
    phys_start: PhysAddr,
    size: u64,
    attributes: MappingAttributes,
  ) -> Result<(), MappingError> {
    if size == 0 || !size.is_multiple_of(PAGE_SIZE as u64) {
      return Err(MappingError::InvalidMappingRange);
    }

    if virt_start
      .checked_add(size as usize)
      .is_none_or(|end| end.addr() > VA_SPACE_SIZE as usize)
      || phys_start
        .checked_add(size)
        .is_none_or(|end| end.addr() > PA_SPACE_SIZE)
    {
      return Err(MappingError::OutsideAddressSpace);
    }

    let mut remaining = size;
    let mut cur_virt = virt_start;
    let mut cur_phys = phys_start;

    while remaining > 0 {
      let mapped_size = if remaining >= (L2_BLOCK_SIZE as u64)
        && cur_virt.is_aligned(L2_BLOCK_SIZE)
        && cur_phys.is_aligned(L2_BLOCK_SIZE)
      {
        self.map_block(cur_virt, cur_phys, attributes)?;
        L2_BLOCK_SIZE as u64
      } else {
        self.map_page(cur_virt, cur_phys, attributes)?;
        PAGE_SIZE as u64
      };

      remaining -= mapped_size;
      cur_virt = cur_virt
        .checked_add(mapped_size as usize)
        .expect("Validated virtual address cannot overflow");

      cur_phys = cur_phys
        .checked_add(mapped_size)
        .expect("Validated physical address cannot overflow");
    }

    Ok(())
  }

  pub fn identity_map(
    &mut self,
    region: MemoryRegion,
    attributes: MappingAttributes,
  ) -> Result<(), MappingError> {
    let virt_start = VirtAddr::new(region.start().addr() as usize);
    self.map_range(virt_start, region.start(), region.size(), attributes)
  }

  #[expect(
    dead_code,
    reason = "Walks page tables to verify mappings in MMU tests"
  )]
  pub fn translate(&self, address: VirtAddr) -> Result<PhysAddr, TranslationError> {
    let translation_addr = TranslationAddress::new(address)?;
    let root = self.pool.get(self.root).expect("Root table must exist");
    let table_addr = root
      .get(translation_addr.l1_index())
      .table_address(TranslationLevel::L1)
      .ok_or(TranslationError::UnmappedAddress)?;
    let l2_handle = self
      .pool
      .handle_from_phys_addr(table_addr)
      .expect("Referenced table must exist in the pool");
    let l2_table = self
      .pool
      .get(l2_handle)
      .expect("Valid handle must have a corresponding table in the pool");
    let l2_desc = l2_table.get(translation_addr.l2_index());

    match l2_desc.kind(TranslationLevel::L2) {
      DescriptorKind::Block => {
        let block_base = l2_desc
          .output_address(TranslationLevel::L2)
          .expect("A L2 block descriptor must contain an output address");

        block_base
          .checked_add(translation_addr.l2_block_offset() as u64)
          .ok_or(TranslationError::AddressOverflow)
      }
      DescriptorKind::Table => {
        let table_addr = l2_desc
          .table_address(TranslationLevel::L2)
          .expect("An L2 table descriptor must contain a table address");
        let l3_handle = self
          .pool
          .handle_from_phys_addr(table_addr)
          .expect("Referenced table must exist in the pool");
        let l3_table = self
          .pool
          .get(l3_handle)
          .expect("Valid handle must have a corresponding table in the pool");
        let desc = l3_table.get(translation_addr.l3_index());
        let page_base = desc
          .output_address(TranslationLevel::L3)
          .ok_or(TranslationError::UnmappedAddress)?;

        page_base
          .checked_add(translation_addr.page_offset() as u64)
          .ok_or(TranslationError::AddressOverflow)
      }
      _ => Err(TranslationError::UnmappedAddress),
    }
  }
}
