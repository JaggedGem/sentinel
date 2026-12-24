ENTRY(_start)

ASSERT(_start == 0x02000000, "Invalid kernel entry address")

SECTIONS
{
  . = 0x02000000;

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
