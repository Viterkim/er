use crate::payload::{Payload, Port, bind};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, P> {
    bind(port, fails)
}

macro_rules! layer {
    ($layer:ident, $error:ident, $number:literal, $before:ident, $source:ty) => {
        #[derive(Debug, thiserror::Error)]
        #[error("{payload}")]
        pub struct $error<P: Payload> {
            pub payload: P,
            pub source: $source,
        }

        #[inline(never)]
        pub fn $layer<P: Payload>(port: u32, fails: bool) -> Result<u32, $error<P>> {
            $before::<P>(port, fails).map_err(|source| $error {
                payload: P::error(port + $number),
                source,
            })
        }
    };
}

layer!(layer1, Layer1, 1, layer0, P);
layer!(layer2, Layer2, 2, layer1, Layer1<P>);
layer!(layer3, Layer3, 3, layer2, Layer2<P>);
layer!(layer4, Layer4, 4, layer3, Layer3<P>);
layer!(layer5, Layer5, 5, layer4, Layer4<P>);
layer!(layer6, Layer6, 6, layer5, Layer5<P>);
layer!(layer7, Layer7, 7, layer6, Layer6<P>);
layer!(layer8, Layer8, 8, layer7, Layer7<P>);

#[derive(Debug, thiserror::Error)]
#[error("port {port} is busy")]
pub struct HundredError {
    pub port: u32,
    pub errors: Vec<Port>,
}

pub fn hundred(ports: impl Iterator<Item = Port>) -> HundredError {
    HundredError {
        port: 85,
        errors: ports.collect(),
    }
}
