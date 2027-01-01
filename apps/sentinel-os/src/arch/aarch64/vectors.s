// Each group of four vectors identifies the source exception level (EL) and stack pointer
// (SP). The slot within the group selects synchronous, normal interrupt (IRQ), fast
// interrupt (FIQ) or system error (SError).
//
// References
// - [Arm Exception model §6, vector offsets and stack selection](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Exception%20model.pdf#page=16)
// - [Rust stack frame](exceptions/context.rs#L11)

.section .text.exceptions, "ax", %progbits

// ============================================================
// Exception vector macro
// ============================================================

.macro vector_entry number
.Lvector\@:
  // Reserve 36 eight-byte slots. Keep offsets in sync with ExceptionContext
  // and preserve the required 16-byte stack alignment across the Rust call.
  sub sp, sp, #288

  // Preserve x0 and x1 before using them.
  stp x0, x1, [sp, #0]

  // Pass the vector identifier.
  mov x0, #\number

  b exception_entry

  // Each vector occupies 128 bytes.
  .space 128 - (. - .Lvector\@)
.endm


// ============================================================
// Exception vector table
// ============================================================

.balign 2048
.global __exception_vectors
.type __exception_vectors, %object

__exception_vectors:

  // Current EL with SP_EL0
  vector_entry 0      // Synchronous
  vector_entry 1      // IRQ
  vector_entry 2      // FIQ
  vector_entry 3      // SError

  // Current EL with SP_EL1
  vector_entry 4      // Synchronous
  vector_entry 5      // IRQ
  vector_entry 6      // FIQ
  vector_entry 7      // SError

  // Lower EL using AArch64
  vector_entry 8      // Synchronous
  vector_entry 9      // IRQ
  vector_entry 10     // FIQ
  vector_entry 11     // SError

  // Lower EL using AArch32
  vector_entry 12     // Synchronous
  vector_entry 13     // IRQ
  vector_entry 14     // FIQ
  vector_entry 15     // SError

.size __exception_vectors, . - __exception_vectors


// ============================================================
// Common exception entry
// ============================================================

.p2align 2
.type exception_entry, %function

exception_entry:

  // Preserve remaining general-purpose registers.
  stp x2,  x3,  [sp, #16]
  stp x4,  x5,  [sp, #32]
  stp x6,  x7,  [sp, #48]
  stp x8,  x9,  [sp, #64]
  stp x10, x11, [sp, #80]
  stp x12, x13, [sp, #96]
  stp x14, x15, [sp, #112]
  stp x16, x17, [sp, #128]
  stp x18, x19, [sp, #144]
  stp x20, x21, [sp, #160]
  stp x22, x23, [sp, #176]
  stp x24, x25, [sp, #192]
  stp x26, x27, [sp, #208]
  stp x28, x29, [sp, #224]

  str x30, [sp, #240]

  // Save the vector identifier.
  str x0, [sp, #248]

  // Preserve exception-specific system registers.
  mrs x1, ESR_EL1
  mrs x2, ELR_EL1
  stp x1, x2, [sp, #256]

  mrs x1, SPSR_EL1
  mrs x2, FAR_EL1
  stp x1, x2, [sp, #272]

  // Extract the exception category from the vector ID.
  //
  // 0 = Synchronous
  // 1 = IRQ
  // 2 = FIQ
  // 3 = SError
  and x1, x0, #3

  // Dispatch IRQ exceptions separately.
  cmp x1, #1
  b.eq .Lhandle_irq

  // Pass a pointer to the exception context.
  mov x0, sp

  // Invoke the Rust fatal exception handler.
  bl exception_handler

  // Fatal exception handlers must not return.
  // Halt defensively if one does.
  msr DAIFSet, #0xf

.Lhalt:
  wfe
  b .Lhalt

.Lhandle_irq:

  // Invoke the Rust IRQ dispatcher.
  mov x0, sp
  bl irq_handler

  // Resume the interrupted execution.
  b exception_return

.size exception_entry, . - exception_entry


// ============================================================
// Common exception return
// ============================================================

.p2align 2
.type exception_return, %function

exception_return:

  // Restore the exception return address and processor state.
  ldr x0, [sp, #264]
  ldr x1, [sp, #272]

  msr ELR_EL1, x0
  msr SPSR_EL1, x1

  // Restore general-purpose registers.
  ldp x0,  x1,  [sp, #0]
  ldp x2,  x3,  [sp, #16]
  ldp x4,  x5,  [sp, #32]
  ldp x6,  x7,  [sp, #48]
  ldp x8,  x9,  [sp, #64]
  ldp x10, x11, [sp, #80]
  ldp x12, x13, [sp, #96]
  ldp x14, x15, [sp, #112]
  ldp x16, x17, [sp, #128]
  ldp x18, x19, [sp, #144]
  ldp x20, x21, [sp, #160]
  ldp x22, x23, [sp, #176]
  ldp x24, x25, [sp, #192]
  ldp x26, x27, [sp, #208]
  ldp x28, x29, [sp, #224]

  ldr x30, [sp, #240]

  // Release the exception context.
  add sp, sp, #288

  // Return to the interrupted execution context.
  eret

.size exception_return, . - exception_return
