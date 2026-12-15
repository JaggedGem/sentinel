use std::{env, path::PathBuf};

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

  println!("cargo:rustc-link-arg=-T{}", linker_script.display());

  println!("cargo:rerun-if-changed={}", linker_script.display());
}
