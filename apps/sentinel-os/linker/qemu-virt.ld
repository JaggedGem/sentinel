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

  .boot_stack (NOLOAD) :  ALIGN(16) {
    __stack_start = .;
    KEEP(*(.boot_stack))
    __stack_end = .;
    . = ALIGN(PAGE_SIZE);
  }
  
  __kernel_end = .;
}
