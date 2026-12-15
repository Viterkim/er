use super::layers;
use crate::payload::{Payload, Port, bind};
use exn::{Exn, IteratorExt, Result, ResultExt};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, P> {
    bind(port, fails).map_err(Exn::new)
}

layers!(Result<u32, P>, |inner, port| inner.or_raise(|| P::error(port)));

pub fn hundred(ports: impl Iterator<Item = Port>) -> Exn<Port> {
    ports.raise(Port(85))
}
