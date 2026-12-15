use crate::{arch::aarch64::current_el, print, println};

pub fn cmd(buf: &[u8]) {
  match buf {
    b"help" => help(),
    b"cpu" => cpu(),
    _ => not_found(buf),
  }
}

fn help() {
  println!("Available commands: help, cpu");
}

fn cpu() {
  println!("Architecture: aarch64");
  println!("Exception level: EL{}", current_el());
}

fn not_found(buf: &[u8]) {
  print!("Command \"");
  for byte in buf {
    print!("{}", *byte as char);
  }
  println!("\" was not found. Use \"help\" to see a list of available commands")
}
