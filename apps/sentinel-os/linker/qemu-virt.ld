ENTRY(_start)

SECTIONS
{
  /* Leave room for the QEMU virt device tree at the start of RAM. */
  . = 0x40080000;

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
