use super::{
  TranslationLevel::*,
  address::{TranslationAddress, TranslationAddressError},
  attributes::MemoryType::*,
  descriptor::{AccessPermission::*, *},
  mapper::{MappingError, TranslationError, TranslationMapper},
  pool::{PoolError, TranslationTablePool},
  table::{TranslationTable, TranslationTableError},
};
use crate::memory::{
  address::{MemoryAddress, PhysAddr, VirtAddr},
  region::MemoryRegion,
};
use pretty_assertions::assert_eq;
use std::sync::Mutex;

fn pa(n: u64) -> PhysAddr {
  PhysAddr::new(n)
}
fn va(n: usize) -> VirtAddr {
  VirtAddr::new(n)
}
fn data() -> MappingAttributes {
  MappingAttributes::new(Normal, ReadWrite, true).unwrap()
}

#[test]
fn translation_indices_partition_the_address() {
  let v = va((2 << 30) | (17 << 21) | (311 << 12) | 0xabc);
  let t = TranslationAddress::new(v).unwrap();
  let reconstructed =
    (t.l1_index() << 30) | (t.l2_index() << 21) | (t.l3_index() << 12) | t.page_offset();
  assert_eq!(va(reconstructed), v);
  assert_eq!((t.l1_index(), t.l2_index(), t.l3_index()), (2, 17, 311));
  assert_eq!((t.page_offset(), t.l2_block_offset()), (0xabc, 0x137abc));
  let last = TranslationAddress::new(va(0xffff_ffff)).unwrap();
  assert_eq!(
    (
      last.l1_index(),
      last.l2_index(),
      last.l3_index(),
      last.page_offset()
    ),
    (3, 511, 511, 4095)
  );
  assert_eq!(
    TranslationAddress::new(va(1 << 32)),
    Err(TranslationAddressError::OutsideAddressSpace)
  );
}

#[test]
fn permission_matrix_and_raw_attribute_bits() {
  for (kind, access, bits) in [
    (Normal, ReadOnly, 0x784),
    (Normal, ReadWrite, 0x704),
    (Device, ReadOnly, 0x780),
    (Device, ReadWrite, 0x700),
  ] {
    assert_eq!(
      MappingAttributes::new(kind, access, true).unwrap().encode(),
      (3 << 53) | bits
    );
    let executable = MappingAttributes::new(kind, access, false);
    if kind == Normal && access == ReadOnly {
      assert_eq!(executable.unwrap().encode(), bits);
    } else {
      assert_eq!(
        executable,
        Err(MappingAttributesError::InvalidMappingAttributes)
      );
    }
  }
}

#[test]
fn descriptor_meaning_depends_on_level() {
  use DescriptorKind::*;
  let invalid = Descriptor::invalid();
  assert!(!invalid.is_valid());
  assert_eq!(invalid.kind(L1), Invalid);
  let table = Descriptor::table(pa(0xffff_f000)).unwrap();
  assert_eq!(table.raw(), 0xffff_f003);
  for level in [L1, L2] {
    assert_eq!(table.kind(level), Table);
    assert_eq!(table.table_address(level), Some(pa(0xffff_f000)));
    assert_eq!(table.output_address(level), None);
  }
  let page = Descriptor::l3_page(pa(0x12000), data()).unwrap();
  assert_eq!(page.kind(L3), Page);
  assert_eq!(page.table_address(L3), None);
  assert_eq!(page.raw(), (3 << 53) | 0x12707);
  assert_eq!(page.output_address(L3), Some(pa(0x12000)));
  let block = Descriptor::l2_block(pa(0x400000), data()).unwrap();
  assert_eq!(
    [L1, L2, L3].map(|l| block.kind(l)),
    [Unsupported, Block, Reserved]
  );
  assert_eq!(block.raw(), (3 << 53) | 0x400705);
  assert_eq!(block.output_address(L2), Some(pa(0x400000)));
  assert_eq!(block.output_address(L3), None);
}

#[test]
fn invalid_descriptor_addresses() {
  for (p, e) in [
    (1, DescriptorError::UnalignedAddress),
    (1 << 32, DescriptorError::OutsideAddressSpace),
  ] {
    assert_eq!(Descriptor::table(pa(p)), Err(e));
    assert_eq!(Descriptor::l3_page(pa(p), data()), Err(e));
    assert_eq!(Descriptor::l2_block(pa(p), data()), Err(e));
  }
  assert_eq!(
    Descriptor::l2_block(pa(4096), data()),
    Err(DescriptorError::UnalignedAddress)
  );
}

#[test]
fn table_mutations_and_reset() {
  let mut t = TranslationTable::empty();
  assert!(t.virt_addr().is_aligned(4096));
  let d = Descriptor::table(pa(4096)).unwrap();
  let other = Descriptor::table(pa(0)).unwrap();
  for i in 0..512 {
    assert_eq!(t.get(i), Descriptor::invalid());
    t.set(i, d).unwrap();
  }
  assert_eq!(
    t.set(511, other),
    Err(TranslationTableError::EntryAlreadyValid)
  );
  assert_eq!(t.get(511), d);
  t.replace(511, other);
  assert_eq!(t.get(511), other);
  t.clear(511);
  assert_eq!(t.get(511), Descriptor::invalid());
  assert_eq!(t.get(510), d);
  t.reset();
  assert!((0..512).all(|i| !t.get(i).is_valid()));
}

#[test]
fn pool_rejects_unallocated_and_misaligned_addresses() {
  let mut pool = TranslationTablePool::<2>::empty();
  let first = pool.allocate().unwrap();
  let base = pool.phys_addr(first).unwrap();
  for p in [
    base.checked_sub(4096),
    base.checked_add(1),
    base.checked_add(4096),
  ] {
    assert_eq!(pool.handle_from_phys_addr(p.unwrap()), None);
  }
  let second = pool.allocate().unwrap();
  assert_eq!(pool.phys_addr(second), base.checked_add(4096));
  assert_eq!(pool.handle_from_phys_addr(base), Some(first));
  assert_eq!(pool.allocate(), Err(PoolError::FullPool));
  let mut empty = TranslationTablePool::<0>::empty();
  assert!(empty.get(first).is_none() && empty.get_mut(first).is_none());
  assert_eq!(empty.phys_addr(first), None);
  assert_eq!(empty.allocate(), Err(PoolError::FullPool));
}

// Static storage keeps the physical addresses stable and within the PA window.
macro_rules! mapper {
  ($name:ident,$count:literal) => {
    static POOL: Mutex<TranslationTablePool<$count>> = Mutex::new(TranslationTablePool::empty());
    let mut pool = POOL.lock().unwrap();
    let root = pool.allocate().unwrap();
    let mut $name = TranslationMapper::new(&mut pool, root);
  };
}

#[test]
fn mixed_range_uses_one_block_between_edge_pages() {
  mapper!(m, 4);
  m.map_range(va(0x1ff000), pa(0x5ff000), 0x202000, data())
    .unwrap();
  for addr in [0x1ff000, 0x1fffff, 0x200000, 0x321234, 0x3fffff, 0x400fff] {
    assert_eq!(m.translate(va(addr)), Ok(pa(addr as u64 + 0x400000)));
  }
  for addr in [0, 0x1fefff, 0x401000, 0x600000, 1 << 30] {
    assert_eq!(
      m.translate(va(addr)),
      Err(TranslationError::UnmappedAddress)
    );
  }
  assert_eq!(
    m.map_page(va(0x200000), pa(0), data()),
    Err(MappingError::MappingConflict)
  );
  assert_eq!(
    m.map_block(va(0), pa(0), data()),
    Err(MappingError::EntryAlreadyValid)
  );
  assert_eq!(
    m.map_page(va(0x400000), pa(0), data()),
    Err(MappingError::EntryAlreadyValid)
  );
  assert_eq!(m.translate(va(0x400000)), Ok(pa(0x800000)));
}

#[test]
fn identity_mapping_crosses_root_boundary_and_reaches_last_byte() {
  mapper!(m, 7);
  m.identity_map(
    MemoryRegion::from_size(pa(0x3fff_f000), 8192).unwrap(),
    data(),
  )
  .unwrap();
  m.identity_map(
    MemoryRegion::from_size(pa(0xffff_f000), 4096).unwrap(),
    data(),
  )
  .unwrap();
  for p in [0x3fff_ffff, 0x4000_0000, 0xffff_ffff] {
    assert_eq!(m.translate(va(p)), Ok(pa(p as u64)));
  }
  assert_eq!(
    m.translate(va(1 << 32)),
    Err(TranslationError::OutsideAddressSpace)
  );
}

#[test]
fn invalid_ranges_and_exhaustion() {
  mapper!(m, 2);
  for size in [0, 1, 4097] {
    assert_eq!(
      m.map_range(va(0), pa(0), size, data()),
      Err(MappingError::InvalidMappingRange)
    );
  }
  for (v, p) in [
    (0xffff_f000, 0),
    (0, 0xffff_f000),
    (usize::MAX, 0),
    (0, u64::MAX),
  ] {
    assert_eq!(
      m.map_range(va(v), pa(p), 8192, data()),
      Err(MappingError::OutsideAddressSpace)
    );
  }
  for (v, p) in [(1, 0), (0, 1)] {
    assert_eq!(
      m.map_page(va(v), pa(p), data()),
      Err(MappingError::UnalignedAddress)
    );
    assert_eq!(
      m.map_block(va(v), pa(p), data()),
      Err(MappingError::UnalignedAddress)
    );
  }
  assert_eq!(
    m.map_page(va(1 << 32), pa(0), data()),
    Err(MappingError::OutsideAddressSpace)
  );
  assert_eq!(
    m.map_page(va(0), pa(1 << 32), data()),
    Err(MappingError::OutsideAddressSpace)
  );
  assert_eq!(
    m.map_page(va(0), pa(0), data()),
    Err(MappingError::Pool(PoolError::FullPool))
  );
  assert_eq!(m.translate(va(0)), Err(TranslationError::UnmappedAddress));
  m.map_block(va(0), pa(0), data()).unwrap();
  assert_eq!(m.translate(va(1)), Ok(pa(1)));
}

#[test]
fn rejects_a_root_that_was_never_allocated_in_this_pool() {
  let mut other = TranslationTablePool::<1>::empty();
  let root = other.allocate().unwrap();
  let mut empty = TranslationTablePool::<1>::empty();
  let mut m = TranslationMapper::new(&mut empty, root);
  assert_eq!(
    m.map_page(va(0), pa(0), data()),
    Err(MappingError::InvalidParentHandle)
  );
}

#[test]
fn unequal_block_offsets_fall_back_to_pages() {
  mapper!(m, 3);
  m.map_range(va(0), pa(4096), 0x200000, data()).unwrap();
  for i in 0..512 {
    let addr = i * 4096 + 123;
    assert_eq!(m.translate(va(addr)), Ok(pa(addr as u64 + 4096)));
  }
}

#[test]
fn validates_initial_mappings_across_blocks_and_pages() {
  mapper!(m, 3);
  let regions = [
    MemoryRegion::from_size(pa(0), 0x200000).unwrap(),
    MemoryRegion::from_size(pa(0x201000), 0x1000).unwrap(),
  ];
  for region in regions {
    m.identity_map(region, data()).unwrap();
  }
  for region in regions {
    for offset in (0..region.size()).step_by(sentinel_layout::PAGE_SIZE) {
      let addr = region.start().addr() + offset;
      assert_eq!(m.translate(va(addr as usize)), Ok(pa(addr)));
    }
  }
}

#[test]
fn reports_missing_interior_page() {
  mapper!(m, 3);
  m.map_page(va(0), pa(0), data()).unwrap();
  m.map_page(va(0x2000), pa(0x2000), data()).unwrap();
  assert_eq!(
    m.translate(va(0x1000)),
    Err(TranslationError::UnmappedAddress)
  );
}

#[test]
fn translates_non_identity_mapping() {
  mapper!(m, 3);
  m.map_page(va(0), pa(0x1000), data()).unwrap();
  assert_eq!(m.translate(va(0)), Ok(pa(0x1000)));
}
