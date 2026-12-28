use core::iter::from_fn;

use crate::memory::{
  address::MemoryAddress,
  region::{MemoryRegion, SubtractResult},
};

const MAX_RESERVATIONS: usize = 32;

pub enum MemoryMapError {
  FullReservationsTable,
  OutsideRamBounds,
}

#[derive(Clone, Copy)]
pub enum ReservationKind {
  Boot,
  Kernel,
  Chainloader,
  PageTables,
  AllocatorMetadata,
  Firmware,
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
  pub fn total_size(&self) -> u64 {
    self.ram.size()
  }

  pub fn reservations(&self) -> impl Iterator<Item = &Reservation> {
    self.reservations[..self.reservation_count]
      .iter()
      .map(|r| r.as_ref().unwrap())
  }

  pub fn unavailable_size(&self) -> u64 {
    let mut reservations = self.reservations();

    let Some(first) = reservations.next() else {
      return 0;
    };

    let mut current_start = first.region.start();
    let mut current_end = first.region.end();
    let mut total = 0u64;

    for reservation in reservations {
      if reservation.region.start() <= current_end {
        current_end = reservation.region.end();
        continue;
      }

      total += current_end.addr() - current_start.addr();

      current_start = reservation.region.start();
      current_end = reservation.region.end();
    }

    total += current_end.addr() - current_start.addr();

    total
  }

  pub fn usable_size(&self) -> u64 {
    self.total_size() - self.unavailable_size()
  }

  pub fn usable_regions(&self) -> impl Iterator<Item = MemoryRegion> + '_ {
    let mut remaining = Some(self.ram);
    let mut reservations = self.reservations();

    from_fn(move || {
      for reservation in reservations.by_ref() {
        let current = remaining.take()?;

        match current.subtract(reservation.region) {
          SubtractResult::Empty => return None,

          SubtractResult::Left(region) => {
            return Some(region);
          }

          SubtractResult::Right(region) => {
            remaining = Some(region);
          }

          SubtractResult::Split { left, right } => {
            remaining = Some(right);
            return Some(left);
          }
        }
      }

      remaining.take()
    })
  }
}
