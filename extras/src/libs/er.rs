use super::layers;
use crate::payload::{Payload, Port, bind};
use er::{Er, ErContextExt, ErResult, ErTree, er_all, er_new};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> ErResult<u32, P> {
    Ok(bind::<P>(port, fails)?)
}

pub mod start {
    use super::*;

    #[derive(Er)]
    pub struct StartErr;

    layers!(ErResult<u32, StartErr>, |inner, _| inner.er(()));
}

pub mod port {
    use super::*;

    #[derive(Er)]
    pub struct PortErr {
        pub port: u32,
    }

    layers!(ErResult<u32, PortErr>, |inner, port| inner.er(port));
}

pub mod load {
    use super::*;
    use crate::payload::path;

    #[derive(Er)]
    pub struct LoadErr {
        pub path: String,
    }

    layers!(ErResult<u32, LoadErr>, |inner, _| inner.er(path()));
}

pub fn hundred_new(ports: impl Iterator<Item = Port>) -> ErTree<port::PortErr> {
    er_new!(85, ports)
}

pub fn hundred_all(ports: impl Iterator<Item = Port>) -> ErResult<Vec<()>, port::PortErr> {
    er_all!(85, ports.map(Err::<(), _>))
}
