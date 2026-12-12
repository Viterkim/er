use super::layers;
use crate::payload::{Payload, Port, bind};
use exn::{Exn, Result, ResultExt};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, P> {
    bind(port, fails).map_err(Exn::new)
}

layers!(Result<u32, P>, |inner, port| inner.or_raise(|| P::error(port)));

pub fn hundred(ports: impl Iterator<Item = Port>) -> Exn<Port> {
    Exn::raise_all(Port(85), ports.map(Exn::new))
}
