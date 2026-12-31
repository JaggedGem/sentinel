use crate::{
  kernel::byte_size::ByteSize,
  memory::{
    address::{MemoryAddress, PhysAddr, VirtAddr},
    map::{MemoryMapBuilder, MemoryMapError, ReservationKind::*},
    region::{MemoryRegion, RangeError, SubtractResult::*},
  },
};
use pretty_assertions::assert_eq;
use sentinel_layout::*;

fn region(start: u64, end: u64) -> MemoryRegion {
  MemoryRegion::new(PhysAddr::new(start), PhysAddr::new(end)).unwrap()
}

#[test]
fn linker_and_loader_addresses() {
  assert_eq!(PAGE_SIZE, 4096);
  assert_eq!(QEMU_RAM_BASE + KERNEL_LOAD_ADDRESS, 0x4008_0000);
  assert_eq!(CHAINLOADER_ADDRESS, 0x0200_0000);
  for a in [KERNEL_LOAD_ADDRESS, CHAINLOADER_ADDRESS, QEMU_RAM_BASE] {
    assert!(a.is_multiple_of(PAGE_SIZE));
  }
}

#[test]
fn binary_units_truncate_without_overflow() {
  for (n, expected) in [
    (0, "0 B"),
    (1023, "1023 B"),
    (1024, "1 KiB"),
    (1536, "1.50 KiB"),
    (1 << 20, "1 MiB"),
    (1 << 30, "1 GiB"),
    (1 << 40, "1 TiB"),
    (1 << 50, "1 PiB"),
    (u64::MAX, "15.99 EiB"),
  ] {
    assert_eq!(ByteSize(n).to_string(), expected);
  }
}

#[test]
fn address_arithmetic() {
  macro_rules! check {
    ($addr:ty,$max:expr) => {{
      let a = <$addr>::new(0x1001);
      assert_eq!(a.to_string(), "0x00001001");
      assert!(!a.is_aligned(4096));
      assert_eq!(a.align_down(4096).addr(), 0x1000);
      let b = a.align_up(4096);
      assert_eq!(b.addr(), 0x2000);
      assert!(b.is_aligned(4096));
      assert_eq!(b.checked_align_up(4096), Some(b));
      assert_eq!(b.checked_sub(4095), Some(a));
      assert_eq!(a.checked_add(4095), Some(b));
      assert_eq!(a.checked_sub(4098), None);
      assert_eq!(<$addr>::new($max).checked_add(1), None);
      assert_eq!(<$addr>::new($max).checked_align_up(2), None);
      for alignment in [0, 3] {
        assert!(std::panic::catch_unwind(|| a.align_down(alignment)).is_err());
      }
      assert!(std::panic::catch_unwind(|| <$addr>::new($max).align_up(2)).is_err());
    }};
  }
  check!(PhysAddr, u64::MAX);
  check!(VirtAddr, usize::MAX);
}

#[test]
fn ranges_are_half_open() {
  let r = region(10, 20);
  assert_eq!(r.size(), 10);
  assert_eq!(r.to_string(), "[0x0000000a; 0x00000014)");
  assert!(r.contains(r.start()) && !r.contains(r.end()));
  assert!(!r.overlaps(region(20, 21)));
  assert!(r.overlaps(region(19, 21)));
  assert_eq!(r.intersection(region(19, 22)), Some(region(19, 20)));
  assert_eq!(r.intersection(region(0, 10)), None);
  assert_eq!(MemoryRegion::from_size(r.start(), 10), Ok(r));
  assert_eq!(
    MemoryRegion::new(r.end(), r.start()),
    Err(RangeError::InvalidBounds)
  );
  assert_eq!(
    MemoryRegion::from_size(r.start(), 0),
    Err(RangeError::ZeroSize)
  );
  assert_eq!(
    MemoryRegion::from_size(r.start(), u64::MAX),
    Err(RangeError::AddressOverflow)
  );
}

#[test]
fn subtraction_covers_all_relative_positions() {
  let r = region(10, 20);
  for (other, result) in [
    (region(0, 10), Right(r)),
    (region(20, 30), Left(r)),
    (r, Empty),
    (region(5, 25), Empty),
    (region(5, 12), Right(region(12, 20))),
    (region(15, 25), Left(region(10, 15))),
    (
      region(12, 15),
      Split {
        left: region(10, 12),
        right: region(15, 20),
      },
    ),
  ] {
    assert_eq!(r.subtract(other), result);
  }
}

#[test]
fn alignment_discards_or_includes_partial_pages() {
  let r = region(1, 31);
  assert_eq!(r.align_inward(8), Ok(region(8, 24)));
  assert_eq!(r.align_outward(8), Ok(region(0, 32)));
  assert_eq!(r.align_inward(16), Err(RangeError::ZeroSize));
  let high = region(u64::MAX - 1, u64::MAX);
  assert_eq!(high.align_inward(8), Err(RangeError::AddressOverflow));
  assert_eq!(high.align_outward(8), Err(RangeError::AddressOverflow));
}

#[test]
fn reservation_bounds_and_capacity() {
  let ram = region(4096, 8192);
  let mut b = MemoryMapBuilder::new(ram);
  for r in [region(0, 5000), region(5000, 9000)] {
    assert!(matches!(
      b.reserve(r, Boot),
      Err(MemoryMapError::OutsideRamBounds)
    ));
  }
  for _ in 0..32 {
    b.reserve(ram, Kernel).unwrap();
  }
  assert!(matches!(
    b.reserve(ram, Boot),
    Err(MemoryMapError::FullReservationsTable)
  ));
  let map = b.finalize();
  assert_eq!(map.reservations().count(), 32);
  assert_eq!(map.usable_size(), 0);
}

#[test]
fn reservations_sorted_and_counted_once() {
  let mut b = MemoryMapBuilder::new(region(0, 0x9000));
  for (r, k) in [
    (region(0x8000, 0x9000), Firmware),
    (region(0x4100, 0x5000), PageTables),
    (region(0, 0x400), Boot),
    (region(0x3100, 0x4800), Kernel),
    (region(0x3200, 0x3300), AllocatorMetadata),
  ] {
    b.reserve(r, k).unwrap();
  }
  let map = b.finalize();
  assert_eq!(
    map
      .reservations()
      .map(|r| r.kind.to_string())
      .collect::<Vec<_>>(),
    [
      "Boot",
      "Kernel",
      "Allocator metadata",
      "Page tables",
      "Firmware"
    ]
  );
  assert_eq!(
    map.usable_regions().collect::<Vec<_>>(),
    [region(0x1000, 0x3000), region(0x5000, 0x8000)]
  );
  assert_eq!(
    (map.total_size(), map.usable_size(), map.unavailable_size()),
    (0x9000, 0x5000, 0x4000)
  );
}

#[test]
fn usable_pages_match_independent_page_scan() {
  let ram = region(1, 0x7001);
  let holes = [
    region(5, 4097),
    region(4097, 5000),
    region(8192, 12288),
    region(8500, 9000),
    region(12288, 13000),
    region(0x5001, 0x7001),
  ];
  for mask in 0..1 << holes.len() {
    let mut b = MemoryMapBuilder::new(ram);
    let mut free = vec![1, 2, 3, 4, 5, 6];
    for (i, h) in holes.iter().enumerate() {
      if mask & (1 << i) != 0 {
        b.reserve(*h, Boot).unwrap();
        free.retain(|p| (*p + 1) * 4096 <= h.start().addr() || *p * 4096 >= h.end().addr());
      }
    }
    let actual = b
      .finalize()
      .usable_regions()
      .flat_map(|r| r.start().addr() / 4096..r.end().addr() / 4096)
      .collect::<Vec<_>>();
    assert_eq!(actual, free, "mask {mask}");
  }
}

#[test]
fn pi_mmio_pages_cover_each_device_once() {
  use crate::platform::{memory::mmio_regions, mmio::MAILBOX_BASE};

  let pages: Vec<_> = mmio_regions().collect();
  assert_eq!(
    pages,
    [
      region(0x3f00_3000, 0x3f00_4000),
      region(0x3f00_b000, 0x3f00_c000),
      region(0x3f10_0000, 0x3f10_1000),
      region(0x3f20_0000, 0x3f20_1000),
      region(0x3f20_1000, 0x3f20_2000),
      region(0x4000_0000, 0x4000_1000),
    ]
  );
  assert_eq!(MAILBOX_BASE, 0x3f00_b880);
}
