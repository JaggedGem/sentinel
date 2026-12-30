//! Build or read a raw kernel image and check it against the loader capacity.
//!
//! References
//! - [Image selection](../../../README.md#build-deploy-and-open-the-console)
//! - [Receiver size check](../../../apps/sentinel-chainloader/src/loader.rs#L13)

use std::{
  env,
  fs::{self, File},
  io::{self, Read},
  os::fd::AsFd,
  path::Path,
  process::{Command, Stdio},
};

use crate::protocol::{MAX_KERNEL_SIZE, encode_size};

pub fn read(path: &Path) -> Result<Vec<u8>, String> {
  let read_error = |error| format!("Could not read image {} ({error}).", path.display());
  let metadata = fs::metadata(path).map_err(read_error)?;
  if !metadata.is_file() {
    return Err(format!("Image {} must be a regular file.", path.display()));
  }
  encode_size(metadata.len()).map_err(|error| format!("Image {}. {error}", path.display()))?;

  let mut bytes = Vec::with_capacity(metadata.len() as usize);
  File::open(path)
    .map_err(read_error)?
    .take(MAX_KERNEL_SIZE + 1)
    .read_to_end(&mut bytes)
    .map_err(read_error)?;
  if bytes.starts_with(b"\x7fELF") {
    return Err(format!(
      "Image {} is an ELF executable. Supply a raw binary made with objcopy -O binary.",
      path.display()
    ));
  }
  encode_size(bytes.len() as u64).map_err(|error| format!("Image {}. {error}", path.display()))?;
  Ok(bytes)
}

pub fn build() -> Result<Vec<u8>, String> {
  eprintln!("Building SentinelOS for Raspberry Pi...");
  let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());

  let probe = Command::new(&cargo)
    .current_dir(&workspace)
    .args(["objcopy", "--version"])
    .output()
    .map_err(|error| format!("Could not run Cargo ({error})."))?;
  if !probe.status.success() {
    return Err(format!(
      "Could not run cargo objcopy. Install it with `cargo install cargo-binutils --locked`.\n{}",
      String::from_utf8_lossy(&probe.stderr).trim_end()
    ));
  }

  let output_dir = workspace.join("target/sentinel-deploy");
  fs::create_dir_all(&output_dir)
    .map_err(|error| format!("Could not create {} ({error}).", output_dir.display()))?;
  let staging = tempfile::tempdir_in(&output_dir).map_err(|error| {
    format!(
      "Could not stage the binary in {} ({error}).",
      output_dir.display()
    )
  })?;
  let raw = staging.path().join("kernel8.img");
  let diagnostics = io::stderr()
    .as_fd()
    .try_clone_to_owned()
    .map_err(|error| format!("Could not route Cargo diagnostics to stderr ({error})."))?;
  let status = Command::new(cargo)
    .current_dir(&workspace)
    .stdout(Stdio::from(diagnostics))
    .args([
      "objcopy",
      "-p",
      "sentinel-os",
      "--release",
      "--no-default-features",
      "--features",
      "rpi3",
      "--target",
      "aarch64-unknown-none-softfloat",
      "--",
      "-O",
      "binary",
    ])
    .arg(&raw)
    .status()
    .map_err(|error| format!("Could not run cargo objcopy ({error})."))?;
  if status.code() == Some(102) {
    return Err("LLVM objcopy is missing. Run `rustup component add llvm-tools-preview`.".into());
  }
  if !status.success() {
    return Err(format!(
      "Raspberry Pi kernel build or objcopy failed ({status})."
    ));
  }

  let image = read(&raw)?;
  let output = output_dir.join("kernel8.img");
  fs::rename(&raw, &output)
    .map_err(|error| format!("Could not save {} ({error}).", output.display()))?;
  Ok(image)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rejects_elf_input_even_with_a_raw_image_filename() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("kernel8.img");
    fs::write(&path, b"\x7fELF").unwrap();
    assert!(read(&path).unwrap_err().contains("ELF executable"));

    let raw = b"\x00\xff\r\n";
    fs::write(&path, raw).unwrap();
    assert_eq!(read(&path).unwrap(), raw);
  }
}
