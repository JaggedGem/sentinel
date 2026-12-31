//! Memory management unit (MMU) translation geometry. Virtual addresses (VA) and physical
//! addresses (PA) each use a 32-bit window in this kernel.
//!
//! References
//! - [Arm Memory management §7, translation granules and block sizes](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=18)
//! - [Address bounds](address.rs#L31)

use sentinel_bitops::bit_mask;
use sentinel_layout::PAGE_SIZE;

use crate::{
  arch::aarch64::{
    cpu::instruction_sync_barrier,
    mmu::{
      attributes::MemoryType,
      descriptor::{AccessPermission, MappingAttributes},
      mapper::TranslationMapper,
      pool::TranslationTablePool,
      registers::{
        check_configured_registers, check_support, config_mair, config_tcr, config_ttbr,
      },
    },
  },
  memory::{
    address::{MemoryAddress, PhysAddr, VirtAddr},
    layout::KernelLayout,
    map::MemoryMap,
    region::MemoryRegion,
  },
  platform::memory::mmio_regions,
  println,
  sync::static_cell::StaticCell,
};

mod address;
mod attributes;
mod descriptor;
mod mapper;
mod pool;
mod registers;
mod table;
#[cfg(test)]
mod tests;

const L2_BLOCK_SIZE: usize = bit_mask!(usize, 21);

const VA_BITS: u32 = 32;
const VA_SPACE_SIZE: u64 = 1u64 << VA_BITS;
const VA_MAX: u64 = VA_SPACE_SIZE - 1;

const PA_BITS: u32 = 32;
const PA_SPACE_SIZE: u64 = 1u64 << PA_BITS;

const TABLE_POOL_CAPACITY: usize = 32;
const _: () = assert!(TABLE_POOL_CAPACITY > 0);

static TABLE_POOL: StaticCell<TranslationTablePool<TABLE_POOL_CAPACITY>> =
  StaticCell::new(TranslationTablePool::empty());

/// Constructs the initial identity-mapped kernel address space.
///
/// Maps kernel sections, usable RAM and platform-specific MMIO
/// with their appropriate access permissions and memory attributes.
///
/// # Safety
///
/// Must be called exclusively by the boot core with interrupts disabled
/// before the MMU is enabled.
/// No concurrent calls from any other execution contexts are permitted.
///
/// # Panics
///
/// Panics if the MMU state has already been acquired,
/// the root table allocation fails, or a region fails to map or validate.
pub unsafe fn init(layout: &KernelLayout, memory_map: &MemoryMap) {
  check_support().unwrap_or_else(|err| {
    panic!("This system is not supported: {:?}", err);
  });

  let pool = unsafe {
    TABLE_POOL
      .take()
      .expect("The MMU init function should have sole ownership of the state")
  };

  let root = pool
    .allocate()
    .expect("The pool must have space for the root table");

  let root_phys = pool
    .phys_addr(root)
    .expect("Root table must have a physical address");

  // SAFETY: The boot core has exclusive access and check_support verified
  // EL1, CPU capabilities, and disabled translation. The kernel table pool
  // owns the root, which we populate below using the matching MAIR indices.
  // TCR disables TTBR1 walks and the following ISB synchronizes the writes.
  unsafe {
    config_mair();
    config_tcr();
    config_ttbr(root_phys);
  }

  instruction_sync_barrier();

  if !check_configured_registers(root_phys) {
    panic!("Register initialization failed");
  }

  let mut mapper = TranslationMapper::new(pool, root);

  let normal_rx = MappingAttributes::new(MemoryType::Normal, AccessPermission::ReadOnly, false)
    .expect("Normal RX mapping attributes must be valid");
  let normal_ro = MappingAttributes::new(MemoryType::Normal, AccessPermission::ReadOnly, true)
    .expect("Normal RO mapping attributes must be valid");
  let normal_rw = MappingAttributes::new(MemoryType::Normal, AccessPermission::ReadWrite, true)
    .expect("Normal RW mapping attributes must be valid");
  let device_rw = MappingAttributes::new(MemoryType::Device, AccessPermission::ReadWrite, true)
    .expect("Device RW mapping attributes must be valid");

  // map kernel reserved regions
  let kernel_regions = [
    (layout.text(), normal_rx),
    (layout.rodata(), normal_ro),
    (layout.writable(), normal_rw),
  ];
  for (region, attrs) in kernel_regions {
    mapper.identity_map(region, attrs).unwrap_or_else(|err| {
      panic!("Failed to map kernel reserved region {}: {:?}", region, err);
    });
  }

  // map usable regions
  for reg in memory_map.usable_regions() {
    mapper.identity_map(reg, normal_rw).unwrap_or_else(|err| {
      panic!("Failed to map usable region {}: {:?}", reg, err);
    });
  }
  // map MMIO regions
  for reg in mmio_regions() {
    mapper.identity_map(reg, device_rw).unwrap_or_else(|err| {
      panic!("Failed to map MMIO region {}: {:?}", reg, err);
    });
  }

  #[cfg(debug_assertions)]
  validate_initial_mappings(
    &mapper,
    kernel_regions
      .into_iter()
      .map(|(region, _)| region)
      .chain(memory_map.usable_regions())
      .chain(mmio_regions()),
  );

  println!("MMU translation tables constructed");
  println!("Root table PA: {}", root_phys);
  println!(
    "Tables allocated: {}/{}\n\n",
    pool.allocated_count(),
    TABLE_POOL_CAPACITY
  );
}

#[cfg(debug_assertions)]
/// Verify that every mapped page translates to its own physical address.
fn validate_initial_mappings<const N: usize>(
  mapper: &TranslationMapper<'_, N>,
  regions: impl IntoIterator<Item = MemoryRegion>,
) {
  for region in regions {
    for addr in (region.start().addr()..region.end().addr()).step_by(PAGE_SIZE) {
      let va = VirtAddr::new(addr as usize);
      assert_eq!(
        mapper.translate(va),
        Ok(PhysAddr::new(addr)),
        "Invalid identity mapping at {va} in region {region}"
      );
    }
  }
}
