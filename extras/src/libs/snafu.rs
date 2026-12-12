use crate::payload::{Payload, Port, bind};
use snafu::{ResultExt, Snafu};

pub fn layer0<P: Payload>(port: u32, fails: bool) -> Result<u32, P> {
    bind(port, fails)
}

macro_rules! layer {
    ($layer:ident, $error:ident, $context:ident, $number:literal, $before:ident, $source:ty) => {
        #[derive(Debug, Snafu)]
        #[snafu(display("{payload}"), context(name($context)))]
        pub struct $error<P: Payload> {
            pub payload: P,
            pub source: $source,
        }

        #[inline(never)]
        pub fn $layer<P: Payload>(port: u32, fails: bool) -> Result<u32, $error<P>> {
            $before::<P>(port, fails).with_context(|_| $context {
                payload: P::error(port + $number),
            })
        }
    };
}

layer!(layer1, Layer1, Layer1Snafu, 1, layer0, P);
layer!(layer2, Layer2, Layer2Snafu, 2, layer1, Layer1<P>);
layer!(layer3, Layer3, Layer3Snafu, 3, layer2, Layer2<P>);
layer!(layer4, Layer4, Layer4Snafu, 4, layer3, Layer3<P>);
layer!(layer5, Layer5, Layer5Snafu, 5, layer4, Layer4<P>);
layer!(layer6, Layer6, Layer6Snafu, 6, layer5, Layer5<P>);
layer!(layer7, Layer7, Layer7Snafu, 7, layer6, Layer6<P>);
layer!(layer8, Layer8, Layer8Snafu, 8, layer7, Layer7<P>);

#[derive(Debug, Snafu)]
#[snafu(display("port {port} is busy"))]
pub struct HundredError {
    pub port: u32,
    pub errors: Vec<Port>,
}

pub fn hundred(ports: impl Iterator<Item = Port>) -> HundredError {
    HundredSnafu {
        port: 85u32,
        errors: ports.collect::<Vec<_>>(),
    }
    .build()
}
