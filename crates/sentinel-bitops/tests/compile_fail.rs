//! Exercise const assertions through rustc because nextest does not run doctests.
use std::{path::Path, process::Command};

#[test]
fn invalid_bit_and_field_bounds_fail_at_compile_time() {
  let temp = tempfile::tempdir().unwrap();
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  let lib = temp.path().join("libsentinel_bitops.rlib");
  let build = Command::new("rustc")
    .args([
      "--edition=2024",
      "--crate-type=rlib",
      "--crate-name=sentinel_bitops",
    ])
    .arg(root.join("src/lib.rs"))
    .arg("-o")
    .arg(&lib)
    .status()
    .unwrap();
  assert!(build.success());
  let source = temp.path().join("invalid.rs");
  for (expression, message) in [
    ("const { bit_mask!(u32,32) }", "bit index out of bounds"),
    (
      "const { field_mask!(u64,0,0) }",
      "bitfield width must be nonzero",
    ),
    (
      "const { field_mask!(u32,0,33) }",
      "bitfield width exceeds word size",
    ),
    (
      "const { field_mask!(u64,63,2) }",
      "bitfield exceeds word bounds",
    ),
    (
      "const { field_value!(u32, 0, 3, 8) }",
      "value exceeds bitfield width",
    ),
    ("0u32.get_bit::<32>()", "bit index out of bounds"),
    ("0u64.get_field::<63, 2>()", "bitfield exceeds word bounds"),
  ] {
    std::fs::write(
      &source,
      format!("use sentinel_bitops::*; fn main() {{ let _ = {expression}; }}"),
    )
    .unwrap();
    let result = Command::new("rustc")
      .current_dir(temp.path())
      .args([
        "--edition=2024",
        "--extern",
        "sentinel_bitops=libsentinel_bitops.rlib",
      ])
      .arg(&source)
      .output()
      .unwrap();
    let errors = String::from_utf8_lossy(&result.stderr);
    assert!(
      !result.status.success() && errors.contains(message),
      "{expression}: {errors}"
    );
  }
}
