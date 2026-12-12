use super::layers;
use crate::payload::{Payload, bind};
use eros::{Context, IntoUnion, Result};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, (P,)> {
    bind::<P>(port, fails).union()
}

layers!(Result<u32, (P,)>, |inner, port| inner.with_context(|| P::text(port)));
