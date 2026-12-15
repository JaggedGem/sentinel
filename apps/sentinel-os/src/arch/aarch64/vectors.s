.section .text.exceptions, "ax", %progbits

.macro vector_entry number
  sub sp, sp, #288

  // Preserve x0 and x1 before using them.
  stp x0, x1, [sp, #0]

  // Pass the vector identifier.
  mov x0, #\number

  b exception_entry

  // Pad the entry to 128 bytes.
  .balign 128
.endm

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


// Common exception entry point.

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

  // Pass a pointer to the exception context.
  mov x0, sp

  // Invoke the Rust exception handler.
  bl exception_handler

  // The handler must never return in this phase.
  msr DAIFSet, #0xf

1:
  wfe
  b 1b

.size exception_entry, . - exception_entry