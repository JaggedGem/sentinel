//! Distinguish absent, malformed, extra and out-of-range command arguments.
//!
//! References
//! - [Required and optional argument parsing](args.rs#L24)

#[derive(Debug)]
pub enum CommandError {
  MissingArgument(&'static str),
  InvalidArgument(&'static str),
  UnexpectedArgument,
  OutOfRange(&'static str),
}

pub type CommandResult<T> = Result<T, CommandError>;
