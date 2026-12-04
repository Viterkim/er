use alloc::string::String;
use core::{convert::Infallible, fmt};

/// Formatting or callback failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErLineError<E> {
    Format(fmt::Error),
    Callback(E),
}

/// Only formats once, no line endings.
pub fn for_each_line(
    value: &(impl fmt::Display + ?Sized),
    mut emit: impl FnMut(&str),
) -> fmt::Result {
    let result: Result<(), ErLineError<Infallible>> = try_for_each_line(value, |l| {
        emit(l);
        Ok(())
    });

    match result {
        Ok(()) => Ok(()),
        Err(ErLineError::Format(e)) => Err(e),
        Err(ErLineError::Callback(e)) => match e {},
    }
}

/// Like `for_each_line()`, but the callback can fail.
pub fn try_for_each_line<E>(
    value: &(impl fmt::Display + ?Sized),
    mut emit: impl FnMut(&str) -> Result<(), E>,
) -> Result<(), ErLineError<E>> {
    let mut text = String::new();
    let rendered = fmt::write(&mut text, format_args!("{value}"));

    for part in text.split_inclusive('\n') {
        let line = match part.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None if rendered.is_err() => break,
            None => part,
        };
        emit(line).map_err(ErLineError::Callback)?;
    }

    rendered.map_err(ErLineError::Format)
}
