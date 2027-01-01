use super::*;
use pretty_assertions::assert_eq;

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

#[test]
fn rejects_non_files_and_invalid_sizes() {
  let d = tempfile::tempdir().unwrap();
  let path = d.path().join("image");
  assert!(read(d.path()).unwrap_err().contains("regular file"));
  assert!(read(&path).unwrap_err().contains("Could not read image"));
  let file = File::create(&path).unwrap();
  assert!(read(&path).unwrap_err().contains("empty"));
  file.set_len(MAX_KERNEL_SIZE + 1).unwrap();
  assert!(read(&path).unwrap_err().contains("too large"));
}
