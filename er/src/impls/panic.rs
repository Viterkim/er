use crate::ErPanic;
use alloc::{boxed::Box, string::String};
use core::{any::Any, fmt};

impl From<Box<dyn Any + Send>> for ErPanic {
    fn from(payload: Box<dyn Any + Send>) -> Self {
        match payload.downcast::<String>() {
            Ok(message) => Self {
                message: Some(*message),
            },
            Err(payload) => Self::from(&*payload),
        }
    }
}
// Borrowed, so you can still `resume_unwind` the payload afterwards.
impl From<&(dyn Any + Send)> for ErPanic {
    fn from(payload: &(dyn Any + Send)) -> Self {
        let message = match payload.downcast_ref::<String>() {
            Some(message) => Some(message.clone()),
            None => payload.downcast_ref::<&str>().copied().map(String::from),
        };

        Self { message }
    }
}
impl From<&Box<dyn Any + Send>> for ErPanic {
    fn from(payload: &Box<dyn Any + Send>) -> Self {
        Self::from(&**payload)
    }
}
impl fmt::Display for ErPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            Some(message) => write!(formatter, "Panic({message:?})"),
            None => formatter.write_str("Panic"),
        }
    }
}
impl fmt::Debug for ErPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
