use super::layers;
use crate::payload::{Payload, bind};
use anyhow::{Context, Result};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32> {
    Ok(bind::<P>(port, fails)?)
}

layers!(Result<u32>, |inner, port| inner
    .with_context(|| P::text(port)));
