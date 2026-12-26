use core::str::{FromStr, SplitAsciiWhitespace};

use super::error::{CommandError, CommandResult};

pub struct Args<'a> {
  inner: SplitAsciiWhitespace<'a>,
}

impl<'a> Args<'a> {
  pub fn new(inner: SplitAsciiWhitespace<'a>) -> Self {
    Self { inner }
  }

  pub fn next(&mut self) -> Option<&'a str> {
    self.inner.next()
  }

  pub fn required(&mut self, name: &'static str) -> CommandResult<&'a str> {
    self.next().ok_or(CommandError::MissingArgument(name))
  }

  pub fn parse<T: FromStr>(&mut self, name: &'static str) -> CommandResult<T> {
    self
      .required(name)?
      .parse::<T>()
      .map_err(|_| CommandError::InvalidArgument(name))
  }

  pub fn parse_optional<T: FromStr>(&mut self, name: &'static str) -> CommandResult<Option<T>> {
    self
      .next()
      .map(|arg| {
        arg
          .parse::<T>()
          .map_err(|_| CommandError::InvalidArgument(name))
      })
      .transpose()
  }

  pub fn finish(&mut self) -> CommandResult<()> {
    if self.next().is_some() {
      return Err(CommandError::UnexpectedArgument);
    }

    Ok(())
  }
}
