/*
 * Link at the relocation destination. The copied image ends before zero-initialized
 * storage.
 *
 * References
 * - [Generated linker symbols](build.rs#L16)
 * - [GNU ld output sections](https://sourceware.org/binutils/docs/ld/SECTIONS.html)
 */

INCLUDE constants.ld

ENTRY(_start)

ASSERT(_start == CHAINLOADER_ADDRESS, "Invalid kernel entry address")

SECTIONS
{
  . = CHAINLOADER_ADDRESS;

  __image_start = .;

  .text : {
    KEEP(*(.text.boot))
    KEEP(*(.text.exceptions))
    *(.text .text.*)
  }

  .rodata : {
    *(.rodata .rodata.*)
  }

  .eh_frame_hdr : {
    *(.eh_frame_hdr)
  }

  .eh_frame : {
    *(.eh_frame)
  }

  .data : {
    *(.data .data.*)
  }

  .got : {
    *(.got .got.*)
  }

  __image_end = .;

  .bss (NOLOAD) : ALIGN(8) {
    __bss_start = .;
    *(.bss .bss.*)
    *(COMMON)
    . = ALIGN(8);
    __bss_end = .;
  }

  .boot_stack (NOLOAD) : {
    KEEP(*(.boot_stack))
  }
}
