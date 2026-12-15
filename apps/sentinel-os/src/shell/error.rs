#[derive(Debug)]
pub enum CommandError {
  MissingArgument(&'static str),
  InvalidArgument(&'static str),
  UnexpectedArgument,
  OutOfRange(&'static str),
}

pub type CommandResult<T> = Result<T, CommandError>;
