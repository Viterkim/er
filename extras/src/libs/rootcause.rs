use super::layers;
use crate::payload::{Payload, Port, bind};
use rootcause::{Report, prelude::*, report_collection::ReportCollection};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, Report> {
    Ok(bind::<P>(port, fails)?)
}

layers!(Result<u32, Report>, |inner, port| Ok(inner.context_with(|| P::text(port))?));

pub fn hundred(ports: impl Iterator<Item = Port>) -> Report<String> {
    let mut errors = ReportCollection::new();
    for port in ports {
        errors.push(report!(port).into_dynamic().into_cloneable());
    }

    errors.context(format!("could not start {}", 85))
}
