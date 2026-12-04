use crate::ErLineError;
use core::{error::Error, fmt};

impl<E> fmt::Display for ErLineError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(_) => formatter.write_str("could not format the error report"),
            Self::Callback(_) => formatter.write_str("line callback failed"),
        }
    }
}
impl<E: Error + 'static> Error for ErLineError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Format(e) => Some(e),
            Self::Callback(e) => Some(e),
        }
    }
}
