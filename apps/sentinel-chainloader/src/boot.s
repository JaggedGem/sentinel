.section .text.boot, "ax", %progbits
.p2align 2
.global _start
.type _start, %function

// Saved program status
.equ SPSR_DAIF, {spsr_daif}
.equ SPSR_EL1H, 0b0101
.equ SPSR_EL2H, 0b1001

// Hypervisor configuration
.equ HCR_RW, {hcr_rw}

// Secure configuration
.equ SCR_NS,  {scr_ns}
.equ SCR_HCE, {scr_hce}
.equ SCR_RW,  {scr_rw}
.equ SCR_RES1, {scr_res1}

_start:
  msr daifset, #0xf

  // Park secondary cores.
  mrs x0, mpidr_el1
  tst x0, #{mpidr_aff0_to_aff2}
  b.ne .Lpark
  tst x0, #{mpidr_aff3}
  b.ne .Lpark

  // Determine the current exception level.
  mrs x0, CurrentEL
  lsr x0, x0, #2

  cmp x0, #3
  b.eq .Lfrom_el3

  cmp x0, #2
  b.eq .Lfrom_el2

  cmp x0, #1
  b.eq .Linit_el1

  b .Lpark

.Lfrom_el3:
  // Configure non-secure AArch64 execution.
  mov x0, #(SCR_NS | SCR_HCE | SCR_RW | SCR_RES1)
  msr scr_el3, x0

  // Disable EL3 architectural feature traps.
  msr cptr_el3, xzr

  // Initialize the EL2 execution environment.
  ldr x0, =0x30c50830
  msr sctlr_el2, x0

  // Return to EL2h with exceptions masked.
  mov x0, #(SPSR_DAIF | SPSR_EL2H)
  msr spsr_el3, x0

  adr x0, .Lfrom_el2
  msr elr_el3, x0

  isb
  eret

.Lfrom_el2:
  // EL1 executes in AArch64.
  mov x0, #HCR_RW
  msr hcr_el2, x0

  // Disable EL2 architectural feature traps.
  mov x0, #0x33ff
  msr cptr_el2, x0
  msr hstr_el2, xzr

  // Allow EL1 access to the physical timer and counter.
  mov x0, #3
  msr cnthctl_el2, x0
  msr cntvoff_el2, xzr

  // Initialize EL1 with MMU and caches disabled.
  ldr x0, =0x30d00800
  msr sctlr_el1, x0

  // Return to EL1h with exceptions masked.
  mov x0, #(SPSR_DAIF | SPSR_EL1H)
  msr spsr_el2, x0

  adr x0, .Linit_el1
  msr elr_el2, x0

  // Allow EL1 access to the physical counter and timer.
  mrs x0, CNTHCTL_EL2
  orr x0, x0, #3
  msr CNTHCTL_EL2, x0

  isb
  eret

.Linit_el1:
  // Explicitly select SP_EL1.
  msr spsel, #1

  // Relocate the chainloader
  adr x0, _start
  ldr x1, =__image_start
  ldr x2, =__image_end

.Lrelocate:
  cmp x1, x2
  b.hs .Lrelocate_done

  ldrb w3, [x0], #1
  strb w3, [x1], #1

  b .Lrelocate

.Lrelocate_done:
  dsb sy
  isb

  ldr x0, =.Lrelocated
  br x0

.Lrelocated:
  // Initialize the kernel stack.
  adrp x0, __boot_stack_top
  add x0, x0, :lo12:__boot_stack_top
  mov sp, x0

  // Initialize BSS.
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

.ltorg
.size _start, . - _start

.section .boot_stack, "aw", %nobits
.balign 16
.space 16 * 1024
__boot_stack_top: