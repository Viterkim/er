pub mod anyhow;
pub mod er;
pub mod eros;
pub mod error_stack;
pub mod exn;
pub mod rootcause;
pub mod snafu;
pub mod thiserror;

#[cfg(test)]
mod test;

// Without the inline(never) the compiler turns all eight into one.
macro_rules! layers {
    ($result:ty, |$inner:ident, $port:pat_param| $context:expr) => {
        $crate::libs::layers! { @one layer1, layer0, 1, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer2, layer1, 2, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer3, layer2, 3, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer4, layer3, 4, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer5, layer4, 5, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer6, layer5, 6, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer7, layer6, 7, $result, |$inner, $port| $context }
        $crate::libs::layers! { @one layer8, layer7, 8, $result, |$inner, $port| $context }
    };
    (@one $layer:ident, $before:ident, $number:literal, $result:ty, |$inner:ident, $port:pat_param| $context:expr) => {
        #[inline(never)]
        pub fn $layer<P: $crate::payload::Payload>(port: u32, fails: bool) -> $result {
            let $inner = $before::<P>(port, fails);
            let $port = port + $number;
            $context
        }
    };
}
pub(crate) use layers;
