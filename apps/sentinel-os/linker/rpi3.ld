INCLUDE constants.ld

ENTRY(_start)

ASSERT(_start == KERNEL_LOAD_ADDRESS, "Invalid kernel entry address")

SECTIONS
{
  . = KERNEL_LOAD_ADDRESS;

  .text : ALIGN(PAGE_SIZE) {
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
