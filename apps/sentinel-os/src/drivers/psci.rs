use core::arch::asm;

const PSCI_VERSION: u32 = 0x8400_0000;
const PSCI_SYSTEM_OFF: u32 = 0x8400_0008;
const PSCI_SYSTEM_RESET: u32 = 0x8400_0009;

fn call(function_id: u32, arg0: u64, arg1: u64, arg2: u64) -> u64 {
  let result: u64;
  unsafe {
    asm!("hvc #0", inlateout("x0") function_id as u64 => result, inlateout("x1") arg0 => _, inlateout("x2") arg1 => _, inlateout("x3") arg2 => _, );
  }

  result
}

pub fn version() -> u32 {
  call(PSCI_VERSION, 0, 0, 0) as u32
}

pub fn system_off() -> ! {
  let result = call(PSCI_SYSTEM_OFF, 0, 0, 0);

  panic!("PSCI SYSTEM_OFF unexpectedly returned: {}", result as i32);
}

pub fn system_reset() -> ! {
  let result = call(PSCI_SYSTEM_RESET, 0, 0, 0);

  panic!("PSCI SYSTEM_RESET unexpectedly returned: {}", result as i32);
}
