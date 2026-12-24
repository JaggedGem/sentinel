ENTRY(_start)

ASSERT(_start == 0x80000, "Invalid kernel entry address")

SECTIONS
{
  . = 0x00080000;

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
