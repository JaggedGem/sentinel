// Enter exception level 1 (EL1) on the primary core. Set up the stack and clear
// zero-initialized storage before calling Rust.
//
// References
// - [Cortex-A53 §4.3.42, secure configuration (SCR_EL3)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=137)
// - [Cortex-A53 §4.3.36, hypervisor configuration (HCR_EL2)](https://documentation-service.arm.com/static/5e907590c8052b1608761100#page=121)
// - [Arm Generic Timer §3.7, EL1 physical timer and traps to EL2](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf#page=12)
// - [Arm Exception model §5, saved state and exception return](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Exception%20model.pdf#page=13)
// - [Entry and image layout](../../../linker/rpi3.ld#L11)

.section .text.boot, "ax", %progbits
.p2align 2
.global _start
.type _start, %function

// The multiprocessor affinity register (MPIDR) identifies the core.
// SPSR holds the saved program status register value,
// ELR the exception return address. DAIF masks debug, asynchronous error,
// interrupt request (IRQ) and fast interrupt request (FIQ) exceptions.
// The h suffix selects the stack pointer belonging to the destination EL.
.equ SPSR_DAIF, {spsr_daif}
.equ SPSR_EL1H, 0b0101
.equ SPSR_EL2H, 0b1001

// HCR and SCR are the hypervisor and secure configuration registers.
// RW selects AArch64, NS selects non-secure execution, HCE enables
// hypervisor calls and RES1 marks bits that must be written as one.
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

  // Synchronize instructions (ISB) before exception return (ERET).
  isb
  eret

.Lfrom_el2:
  // EL1 executes in AArch64.
  mov x0, #HCR_RW
  msr hcr_el2, x0

  // CPTR controls coprocessor traps. HSTR controls traps for AArch32
  // system registers. Disable trapping before dropping to EL1.
  mov x0, #0x33ff
  msr cptr_el2, x0
  msr hstr_el2, xzr

  // CNTHCTL bits 1 and 0 permit EL1 physical timer and counter access.
  // CNTVOFF sets the virtual counter offset to zero.
  mov x0, #3
  msr cnthctl_el2, x0
  msr cntvoff_el2, xzr

  // The system control register (SCTLR) requires some bits to be one.
  // Leave the memory management unit (MMU) and cache enable bits clear.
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

  // Initialize the kernel stack.
  adrp x0, __boot_stack_top
  add x0, x0, :lo12:__boot_stack_top
  mov sp, x0

  // Clear BSS (block started by symbol), the zero-initialized data section.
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