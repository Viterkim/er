use super::layers;
use crate::payload::{Payload, Port, bind};
use error_stack::{Report, ResultExt};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, Report<P>> {
    Ok(bind::<P>(port, fails)?)
}

layers!(Result<u32, Report<P>>, |inner, port| inner.change_context_lazy(|| P::error(port)));

pub fn hundred(ports: impl Iterator<Item = Port>) -> Option<Report<Port>> {
    let errors: Option<Report<[Port]>> = ports.map(Report::new).collect();

    errors.map(|errors| errors.change_context(Port(85)))
}
