use std::{env, path::PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());

    let linker_script = manifest_dir.join("linker.ld");

    println!("cargo::rerun-if-changed=linker.ld");

    println!(
        "cargo::rustc-link-arg-bin=sentinel-os=-T{}",
        linker_script.display()
    );
}
