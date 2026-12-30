//! Read linker symbol addresses as section boundaries. Writable memory extends through
//! zero-initialized storage and the boot stack.
//!
//! References
//! - [Pi kernel sections](../../linker/rpi3.ld#L13)
//! - [QEMU kernel sections](../../linker/qemu-virt.ld#L13)

use crate::memory::{
  address::{MemoryAddress, PhysAddr},
  region::MemoryRegion,
};

unsafe extern "C" {
  static __kernel_start: [u8; 0];
  static __kernel_end: [u8; 0];
  static __text_start: [u8; 0];
  static __text_end: [u8; 0];
  static __rodata_start: [u8; 0];
  static __rodata_end: [u8; 0];
  static __data_start: [u8; 0];
}

pub struct KernelLayout {
  image: MemoryRegion,
  #[expect(dead_code, reason = "Records bounds for executable page mappings")]
  text: MemoryRegion,
  #[expect(dead_code, reason = "Records bounds for read-only page mappings")]
  rodata: MemoryRegion,
  #[expect(dead_code, reason = "Records bounds for writable page mappings")]
  writable: MemoryRegion,
}

impl KernelLayout {
  pub fn from_linker() -> Self {
    let start_ptr = &raw const __kernel_start;
    let end_ptr = &raw const __kernel_end;
    let image = MemoryRegion::new(
      PhysAddr::new(start_ptr.addr() as u64),
      PhysAddr::new(end_ptr.addr() as u64),
    )
    .expect("The kernel image must occupy a valid region in memory");

    let start_ptr = &raw const __text_start;
    let end_ptr = &raw const __text_end;
    let text = MemoryRegion::new(
      PhysAddr::new(start_ptr.addr() as u64),
      PhysAddr::new(end_ptr.addr() as u64),
    )
    .expect("The executable section must occupy a valid region in memory");

    let start_ptr = &raw const __rodata_start;
    let end_ptr = &raw const __rodata_end;
    let rodata = MemoryRegion::new(
      PhysAddr::new(start_ptr.addr() as u64),
      PhysAddr::new(end_ptr.addr() as u64),
    )
    .expect("The readonly data section must occupy a valid region in memory");

    let start_ptr = &raw const __data_start;
    let end_ptr = &raw const __kernel_end;
    let writable = MemoryRegion::new(
      PhysAddr::new(start_ptr.addr() as u64),
      PhysAddr::new(end_ptr.addr() as u64),
    )
    .expect("The writable section must occupy a valid region in memory");

    Self {
      image,
      text,
      rodata,
      writable,
    }
  }

  pub fn image(&self) -> MemoryRegion {
    self.image
  }

  #[expect(dead_code, reason = "Exposes the executable text range for MMU setup")]
  pub fn text(&self) -> MemoryRegion {
    self.text
  }

  #[expect(dead_code, reason = "Exposes the read-only data range for MMU setup")]
  pub fn rodata(&self) -> MemoryRegion {
    self.rodata
  }

  #[expect(dead_code, reason = "Exposes the writable data range for MMU setup")]
  pub fn writable(&self) -> MemoryRegion {
    self.writable
  }
}
