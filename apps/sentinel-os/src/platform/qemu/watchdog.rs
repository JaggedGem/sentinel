//! With no watchdog on this board, waits only need to consider the caller’s deadline.
//!
//! References
//! - [Deadline selection](../../sync/wait.rs#L31)

/// No hardware watchdog is configured on QEMU virt.
#[inline]
pub fn service() {}

#[inline]
pub fn next_feed_deadline() -> Option<u64> {
  None
}
