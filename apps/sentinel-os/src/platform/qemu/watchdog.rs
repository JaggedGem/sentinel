/// No hardware watchdog is configured on QEMU virt.
#[inline]
pub fn service() {}

#[inline]
pub fn next_feed_deadline() -> Option<u64> {
  None
}
