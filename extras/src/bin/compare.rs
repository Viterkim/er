use er::{ErContextExt, ErMain};
use er_extras::{
    bench::{Case, measure, print},
    libs,
    payload::{Load, Port, Start},
};
use std::hint::black_box;

macro_rules! table {
    ($name:literal, $fails:expr, $layer:ident::<$payload:ident>, $er:expr) => {
        [
            Case::new($name, "Er", |call| $er(call, $fails(call))),
            table!(@one $name, "thiserror", thiserror, $fails, $layer, $payload),
            table!(@one $name, "SNAFU", snafu, $fails, $layer, $payload),
            table!(@one $name, "Eros", eros, $fails, $layer, $payload),
            table!(@one $name, "Anyhow", anyhow, $fails, $layer, $payload),
            table!(@one $name, "Exn", exn, $fails, $layer, $payload),
            table!(@one $name, "error-stack", error_stack, $fails, $layer, $payload),
            table!(@one $name, "rootcause", rootcause, $fails, $layer, $payload),
        ]
    };
    (@one $name:literal, $library:literal, $module:ident, $fails:expr, $layer:ident, $payload:ident) => {
        Case::new($name, $library, |call| {
            libs::$module::$layer::<$payload>(call, $fails(call))
        })
    };
}

fn always(_: u32) -> bool {
    black_box(true)
}

fn half(call: u32) -> bool {
    call.is_multiple_of(2)
}

fn ports() -> impl Iterator<Item = Port> {
    (0..black_box(100)).map(Port)
}

fn main() -> ErMain {
    let mut cases = Vec::new();

    cases.extend(table!(
        "Just the error",
        always,
        layer0::<Port>,
        libs::er::layer0::<Port>
    ));
    cases.extend(table!(
        "One error around it",
        always,
        layer1::<Port>,
        libs::er::port::layer1::<Port>
    ));

    cases.extend(table!(
        "Eight layers, no data",
        half,
        layer8::<Start>,
        libs::er::start::layer8::<Start>
    ));
    cases.extend(table!(
        "Eight layers, a u32",
        half,
        layer8::<Port>,
        libs::er::port::layer8::<Port>
    ));
    cases.extend(table!(
        "Eight layers, a path",
        half,
        layer8::<Load>,
        libs::er::load::layer8::<Load>
    ));

    let hundred = "Hundred errors";
    cases.extend([
        Case::new(hundred, "Er, er_new!", |_| libs::er::hundred_new(ports())),
        Case::new(hundred, "Er, er_all!", |_| libs::er::hundred_all(ports())),
        Case::new(hundred, "thiserror Vec", |_| {
            libs::thiserror::hundred(ports())
        }),
        Case::new(hundred, "SNAFU Vec", |_| libs::snafu::hundred(ports())),
        Case::new(hundred, "Exn", |_| libs::exn::hundred(ports())),
        Case::new(hundred, "error-stack", |_| {
            libs::error_stack::hundred(ports())
        }),
        Case::new(hundred, "rootcause", |_| libs::rootcause::hundred(ports())),
    ]);

    let mut rows = measure(env!("CARGO_BIN_NAME"), &cases).er(())?;
    for table in rows.chunk_by_mut(|a, b| a.table == b.table) {
        table.sort_by(|a, b| a.nanos.total_cmp(&b.nanos));
    }

    print(&rows);
    Ok(())
}
