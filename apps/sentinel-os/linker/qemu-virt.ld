/*
 * Place boot code first and export page-aligned boundaries for the kernel memory map.
 *
 * References
 * - [Generated linker symbols](../build.rs#L27)
 * - [GNU ld output sections](https://sourceware.org/binutils/docs/ld/SECTIONS.html)
 */

INCLUDE constants.ld

ENTRY(_start)

SECTIONS
{
  /* Leave room for the QEMU virt device tree at the start of RAM. */
  . = QEMU_RAM_BASE + KERNEL_LOAD_ADDRESS;

  __kernel_start = .;

  .text : ALIGN(PAGE_SIZE) {
    __text_start = .;
    KEEP(*(.text.boot))
    KEEP(*(.text.exceptions))
    *(.text .text.*)

    . = ALIGN(PAGE_SIZE);
    __text_end = .;
  }

  .rodata : ALIGN(PAGE_SIZE) {
    __rodata_start = .;
    *(.rodata .rodata.*)
  }

  .eh_frame_hdr : {
    *(.eh_frame_hdr)
  }

  .eh_frame : {
    *(.eh_frame)
  }

  . = ALIGN(PAGE_SIZE);
  __rodata_end = .;

  .data : ALIGN(PAGE_SIZE) {
    __data_start = .;
    *(.data .data.*)

    __data_end = .;
  }

  .bss (NOLOAD) : ALIGN(8) {
    __bss_start = .;
    *(.bss .bss.*)
    *(COMMON)
    . = ALIGN(8);
    __bss_end = .;
  }

  .boot_stack (NOLOAD) : ALIGN(16) {
    __stack_start = .;
    KEEP(*(.boot_stack))
    __stack_end = .;
    . = ALIGN(PAGE_SIZE);
  }
  
  __kernel_end = .;
}

ASSERT(_start == __kernel_start, "Invalid kernel entry")

ASSERT(__kernel_start % PAGE_SIZE == 0, "Unaligned kernel start")
ASSERT(__text_end % PAGE_SIZE == 0, "Unaligned text end")
ASSERT(__rodata_end % PAGE_SIZE == 0, "Unaligned rodata end")
ASSERT(__kernel_end % PAGE_SIZE == 0, "Unaligned kernel end")

ASSERT(__text_end == __rodata_start, "Invalid text/rodata boundary")
ASSERT(__rodata_end == __data_start, "Invalid rodata/data boundary")