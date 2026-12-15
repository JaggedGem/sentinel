use crate::print;

pub fn cmd(buf: &[u8]) {
  match buf {
    b"help" => help(),
    _ => not_found(buf),
  }
}

fn help() {
  print!("Available commands: help");
}

fn not_found(buf: &[u8]) {
  print!("Command ");
  for byte in buf {
    print!("{}", *byte as char);
  }
  print!(" was not found. Use \"help\" to see a list of available commands")
}
