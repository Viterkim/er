use std::{
    error::Error,
    fmt::{Debug, Display},
    hint::black_box,
};

pub trait Payload: Error + Send + Sync + 'static {
    type Text: Debug + Display + Into<eros::ContextValue> + Send + Sync + 'static;

    fn error(port: u32) -> Self;
    fn text(port: u32) -> Self::Text;
}

#[derive(Debug, thiserror::Error)]
#[error("could not start")]
pub struct Start;
impl Payload for Start {
    type Text = &'static str;

    fn error(_: u32) -> Self {
        Self
    }

    fn text(_: u32) -> Self::Text {
        "could not start"
    }
}

#[derive(Debug, thiserror::Error)]
#[error("port {0} is busy")]
pub struct Port(pub u32);
impl Payload for Port {
    type Text = String;

    fn error(port: u32) -> Self {
        Self(port)
    }

    fn text(port: u32) -> Self::Text {
        format!("port {port} is busy")
    }
}

#[derive(Debug, thiserror::Error)]
#[error("could not load {0}")]
pub struct Load(pub String);
impl Payload for Load {
    type Text = String;

    fn error(_: u32) -> Self {
        Self(path().to_owned())
    }

    fn text(_: u32) -> Self::Text {
        format!("could not load {}", path())
    }
}

pub fn path() -> &'static str {
    black_box("settings/85.toml")
}

#[inline(never)]
pub fn bind<P: Payload>(port: u32, fails: bool) -> Result<u32, P> {
    if fails { Err(P::error(port)) } else { Ok(port) }
}
