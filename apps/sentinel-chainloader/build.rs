//! Generate constants.ld from the shared address definitions and pass the selected script
//! to the linker.
//!
//! References
//! - [Shared address constants](../../crates/sentinel-layout/constants.rs#L10)
//! - [Linker INCLUDE command](https://sourceware.org/binutils/docs/ld/File-Commands.html)

use std::{env, fs, path::PathBuf};

use sentinel_layout::CHAINLOADER_ADDRESS;

fn main() {
  let linker_script = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("linker.ld");

  let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
  fs::write(
    out_dir.join("constants.ld"),
    format!("CHAINLOADER_ADDRESS = {CHAINLOADER_ADDRESS:#x};\n"),
  )
  .expect("Failed to write linker constants");

  println!("cargo:rustc-link-search={}", out_dir.display());
  println!("cargo:rustc-link-arg=-T{}", linker_script.display());

  println!("cargo:rerun-if-changed={}", linker_script.display());
}
