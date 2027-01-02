//! Generate constants.ld from the shared address definitions and pass the selected script
//! to the linker.
//!
//! References
//! - [Shared address constants](../../crates/sentinel-layout/constants.rs#L10)
//! - [Linker INCLUDE command](https://sourceware.org/binutils/docs/ld/File-Commands.html)

use std::{env, fs, path::PathBuf};

use sentinel_layout::{KERNEL_LOAD_ADDRESS, PAGE_SIZE, QEMU_RAM_BASE};

fn main() {
  let platform = match (
    env::var_os("CARGO_FEATURE_QEMU_VIRT").is_some(),
    env::var_os("CARGO_FEATURE_RPI3").is_some(),
  ) {
    (true, false) => "qemu-virt",
    (false, true) => "rpi3",
    _ => panic!("Select exactly one platform"),
  };

  let linker_script = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
    .join("linker")
    .join(format!("{platform}.ld"));

  let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
  fs::write(
    out_dir.join("constants.ld"),
    format!(
      "PAGE_SIZE = {PAGE_SIZE:#x};\nKERNEL_LOAD_ADDRESS = {KERNEL_LOAD_ADDRESS:#x};\nQEMU_RAM_BASE = {QEMU_RAM_BASE:#x};\n"
    ),
  )
  .expect("Failed to write linker constants");

  println!("cargo:rustc-link-search={}", out_dir.display());
  println!("cargo:rustc-link-arg=-T{}", linker_script.display());

  println!("cargo:rerun-if-changed={}", linker_script.display());
}
