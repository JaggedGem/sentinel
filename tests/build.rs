fn main() {
  // The kernel encodes identity-mapped table pointers in a 32-bit PA window.
  // Keep static test pools below 4 GiB on x86-64 Linux.
  println!("cargo:rustc-link-arg-tests=-no-pie");
}
