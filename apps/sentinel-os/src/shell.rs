use crate::{
  arch::aarch64::cpu::{current_el, trigger_breakpoint},
  console::read_line,
  print, println,
};

pub fn run() {
  loop {
    print!("sentinel> ");
    let mut buf = [0u8; 128];

    let written = read_line(&mut buf);

    let slice: &[u8] = &buf[..written];

    cmd(slice);

    println!()
  }
}

fn cmd(buf: &[u8]) {
  match buf {
    b"help" => help(),
    b"cpu" => cpu(),
    b"fault" => fault(),
    _ => not_found(buf),
  }
}

fn help() {
  println!("Available commands: help, cpu, fault");
}

fn cpu() {
  println!("Architecture: aarch64");
  println!("Exception level: EL{}", current_el());
}

fn fault() {
  trigger_breakpoint();
}

fn not_found(buf: &[u8]) {
  print!("Command \"");
  for byte in buf {
    print!("{}", *byte as char);
  }
  println!("\" was not found. Use \"help\" to see a list of available commands")
}
