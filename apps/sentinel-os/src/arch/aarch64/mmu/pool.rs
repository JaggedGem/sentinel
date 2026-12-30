use crate::{
  arch::aarch64::mmu::table::TranslationTable,
  memory::address::{MemoryAddress, PhysAddr},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolError {
  FullPool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableHandle(usize);

pub struct TranslationTablePool<const N: usize> {
  tables: [TranslationTable; N],
  next_free: usize,
}

impl<const N: usize> TranslationTablePool<N> {
  pub const fn empty() -> Self {
    Self {
      tables: [const { TranslationTable::empty() }; _],
      next_free: 0,
    }
  }

  pub const fn allocate(&mut self) -> Result<TableHandle, PoolError> {
    if self.next_free == N {
      return Err(PoolError::FullPool);
    }

    let cur = self.next_free;
    // todo: implement freeing/reusing then uncomment the below line
    // self.tables[cur] = TranslationTable::empty();

    self.next_free += 1;

    Ok(TableHandle(cur))
  }

  pub const fn get(&self, handle: TableHandle) -> Option<&TranslationTable> {
    if handle.0 >= self.next_free {
      return None;
    }

    Some(&self.tables[handle.0])
  }

  pub const fn get_mut(&mut self, handle: TableHandle) -> Option<&mut TranslationTable> {
    if handle.0 >= self.next_free {
      return None;
    }

    Some(&mut self.tables[handle.0])
  }

  pub fn phys_addr(&self, handle: TableHandle) -> Option<PhysAddr> {
    let table = self.get(handle)?;

    Some(PhysAddr::new(table.virt_addr().addr() as u64))
  }
}
