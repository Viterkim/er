use crate::{ErContextExt, ErMake, ErPanicExt, ErPanicTextExt, ErResult};
use alloc::{borrow::ToOwned, boxed::Box, format, string::String};
use core::{any::Any, error::Error};

impl<T, Mode> ErPanicExt<Mode> for Result<T, Box<dyn Any + Send>> {
    type Ok = T;

    #[track_caller]
    fn er_panic<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self {
            Ok(value) => Ok(value),
            Err(panic) => Err(panic.er_panic_text()).er(error),
        }
    }
}

impl ErPanicTextExt for &(dyn Any + Send) {
    fn er_panic_text(self) -> String {
        let message = match self.downcast_ref::<String>() {
            Some(message) => Some(message.as_str()),
            None => self.downcast_ref::<&str>().copied(),
        };

        match message {
            Some(message) => format!("panicked: {message}"),
            None => "panicked without a message".to_owned(),
        }
    }
}
// A `&Box` is `Any` too, so without this one it never finds the text inside.
impl ErPanicTextExt for &Box<dyn Any + Send> {
    fn er_panic_text(self) -> String {
        (&**self).er_panic_text()
    }
}
impl ErPanicTextExt for Box<dyn Any + Send> {
    fn er_panic_text(self) -> String {
        (&*self).er_panic_text()
    }
}
