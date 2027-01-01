//! Build a physical memory map without heap allocation. Reservations may overlap. Only
//! whole pages outside their union are usable.
//!
//! References
//! - [Region subtraction](region.rs#L81)
//! - [Page size](../../../../crates/sentinel-layout/constants.rs#L10)

use core::iter::from_fn;

use crate::memory::{
  PAGE_SIZE,
  region::{MemoryRegion, SubtractResult},
};

const MAX_RESERVATIONS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryMapError {
  FullReservationsTable,
  OutsideRamBounds,
}

#[derive(Clone, Copy)]
pub enum ReservationKind {
  Boot,
  Kernel,
  #[expect(dead_code, reason = "Identifies RAM reserved for MMU page tables")]
  PageTables,
  #[expect(dead_code, reason = "Marks RAM reserved for page allocator metadata")]
  AllocatorMetadata,
  #[expect(dead_code, reason = "Identifies RAM reserved for platform firmware")]
  Firmware,
}

impl core::fmt::Display for ReservationKind {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    match self {
      Self::AllocatorMetadata => write!(f, "Allocator metadata"),
      Self::Boot => write!(f, "Boot"),
      Self::Firmware => write!(f, "Firmware"),
      Self::Kernel => write!(f, "Kernel"),
      Self::PageTables => write!(f, "Page tables"),
    }
  }
}

#[derive(Clone, Copy)]
pub struct Reservation {
  pub region: MemoryRegion,
  pub kind: ReservationKind,
}

pub struct MemoryMap {
  ram: MemoryRegion,
  reservations: [Option<Reservation>; MAX_RESERVATIONS],
  reservation_count: usize,
}

pub struct MemoryMapBuilder {
  ram: MemoryRegion,
  reservations: [Option<Reservation>; MAX_RESERVATIONS],
  next_free_slot: usize,
}

impl MemoryMapBuilder {
  pub fn new(ram: MemoryRegion) -> Self {
    Self {
      ram,
      reservations: [None; MAX_RESERVATIONS],
      next_free_slot: 0,
    }
  }

  /// Record a range entirely inside RAM. Overlapping reservations retain their individual labels.
  pub fn reserve(
    &mut self,
    region: MemoryRegion,
    kind: ReservationKind,
  ) -> Result<(), MemoryMapError> {
    if self.next_free_slot == MAX_RESERVATIONS {
      return Err(MemoryMapError::FullReservationsTable);
    }

    if region.start() < self.ram.start() || region.end() > self.ram.end() {
      return Err(MemoryMapError::OutsideRamBounds);
    }

    let reservation = Reservation { region, kind };

    self.reservations[self.next_free_slot] = Some(reservation);
    self.next_free_slot += 1;

    Ok(())
  }

  pub fn finalize(mut self) -> MemoryMap {
    self.reservations[..self.next_free_slot]
      .sort_unstable_by_key(|entry| entry.as_ref().unwrap().region.start());

    MemoryMap {
      ram: self.ram,
      reservations: self.reservations,
      reservation_count: self.next_free_slot,
    }
  }
}

impl MemoryMap {
  pub fn into_builder(self) -> MemoryMapBuilder {
    MemoryMapBuilder {
      ram: self.ram,
      reservations: self.reservations,
      next_free_slot: self.reservation_count,
    }
  }

  pub fn ram(&self) -> MemoryRegion {
    self.ram
  }

  pub fn reservations(&self) -> impl Iterator<Item = &Reservation> {
    self.reservations[..self.reservation_count]
      .iter()
      .map(|r| r.as_ref().unwrap())
  }

  pub fn unavailable_size(&self) -> u64 {
    self.ram.size() - self.usable_size()
  }

  pub fn usable_size(&self) -> u64 {
    self.usable_regions().map(|region| region.size()).sum()
  }

  /// Walk reservations in ascending address order. Once a gap lies to the
  /// left of the next reservation, no later entry can cover it. Round both
  /// ends inward to keep partially reserved pages out of the result.
  pub fn usable_regions(&self) -> impl Iterator<Item = MemoryRegion> + '_ {
    let mut remaining = Some(self.ram);
    let mut reservations = self.reservations();

    from_fn(move || {
      for reservation in reservations.by_ref() {
        let current = remaining.take()?;

        match current.subtract(reservation.region) {
          SubtractResult::Empty => return None,

          SubtractResult::Left(region) => match region.align_inward(PAGE_SIZE) {
            Ok(val) => return Some(val),
            Err(_) => continue,
          },

          SubtractResult::Right(region) => {
            remaining = Some(region);
          }

          SubtractResult::Split { left, right } => {
            remaining = Some(right);
            match left.align_inward(PAGE_SIZE) {
              Ok(val) => return Some(val),
              Err(_) => continue,
            }
          }
        }
      }

      remaining
        .take()
        .and_then(|val| val.align_inward(PAGE_SIZE).ok())
    })
  }
}
