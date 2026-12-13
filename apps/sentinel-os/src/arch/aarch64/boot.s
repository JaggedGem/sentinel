.section .text.boot, "ax", %progbits
.p2align 2
.global _start
.type _start, %function
_start:
  msr daifset, #0xf

  // Only the core with all four affinity fields zero owns the boot stack.
  mrs x0, mpidr_el1
  tst x0, #0x00ffffff
  b.ne .Lpark
  tst x0, #0xff00000000
  b.ne .Lpark

  adrp x0, __boot_stack_top
  add x0, x0, :lo12:__boot_stack_top
  mov sp, x0

  adrp x0, __bss_start
  add x0, x0, :lo12:__bss_start
  adrp x1, __bss_end
  add x1, x1, :lo12:__bss_end
.Lzero_bss:
  cmp x0, x1
  b.hs .Lenter_kernel
  str xzr, [x0], #8
  b .Lzero_bss

.Lenter_kernel:
  b kernel_main

.Lpark:
  wfe
  b .Lpark
.size _start, . - _start

.section .boot_stack, "aw", %nobits
.balign 16
.space 16 * 1024
__boot_stack_top:
