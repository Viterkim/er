use er::*;
use std::{cell::Cell, fmt};

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn label() -> String {
    CALLS.with(|calls| calls.set(calls.get() + 1));
    "fallback".into()
}

#[derive(Er)]
#[er(fmt = "{path}")]
struct Context<T> {
    path: String,
    #[er(default)]
    data: T,
    #[er(default = label())]
    label: String,
}

struct Payload;

#[test]
fn macros() {
    fn all(input: Result<u8, fmt::Error>) -> ErResult<(), Context<()>> {
        er_all!(|_| "batch", [input])
    }

    fn bail() -> ErResult<(), Context<()>> {
        er_bail!(|_| "settings");
    }

    let iterator: ErResult<(), Context<()>> =
        er_all!(|_| "batch", [Err::<u8, _>(fmt::Error)].into_iter());
    let values: ErResult<(u8,), Context<()>> = er_try!(|_| "batch", [Err::<u8, _>(fmt::Error)]);
    let errors = [
        all(Err(fmt::Error)).unwrap_err(),
        iterator.unwrap_err(),
        values.unwrap_err(),
        bail().unwrap_err(),
    ];
    assert!(errors.into_iter().all(|tree| tree.top.label == "fallback"));
}

#[test]
fn fields() {
    fn value(input: Result<(), &str>) -> ErResult<(), Context<()>> {
        input.er_val(|v| v)
    }

    CALLS.with(|calls| calls.set(0));
    let _ = value(Ok(()));
    assert_eq!(CALLS.with(Cell::get), 0);

    assert_eq!(value(Err("settings")).unwrap_err().top.label, "fallback");

    fn explicit(input: Result<(), &str>) -> ErResult<(), Context<Payload>> {
        input.er_val(|v| (v, Payload, "supplied"))
    }

    let tree = explicit(Err("settings")).unwrap_err();
    let Payload = tree.top.data;
    assert_eq!(tree.top.label, "supplied");

    #[derive(Er)]
    struct AllDefault {
        #[er(default)]
        count: u8,
        #[er(default = label())]
        label: String,
    }

    let empty: [ErResult<(), AllDefault>; 4] = [
        Err(fmt::Error).er(()),
        Err(7_u8).er_val(|_| ()),
        Err(fmt::Error).er_with(|_| ()),
        (|| er_bail!(|_| ()))(),
    ];
    assert_eq!(
        empty.map(|result| result.unwrap_err().top.label),
        ["fallback"; 4]
    );

    type Pair = ((u8, u8),);

    #[derive(Er)]
    struct Alias {
        pair: Pair,
        #[er(default)]
        data: u8,
    }

    fn alias(pair: Pair) -> ErResult<(), Alias> {
        Err(pair).er_val(|v| v)
    }

    assert_eq!(alias(((7, 85),)).unwrap_err().top.pair, ((7, 85),));

    fn callback() -> u8 {
        85
    }

    #[derive(Er)]
    #[er(fmt = "{name}")]
    struct Data {
        name: String,
        #[er(default = callback)]
        callback: fn() -> u8,
    }

    fn data() -> ErResult<(), Data> {
        Err("callback").er_val(|v| v)
    }

    assert_eq!((data().unwrap_err().top.callback)(), 85);

    #[derive(Er)]
    struct Optional {
        path: String,
        #[er(default = Some(85))]
        value: Option<u8>,
    }

    fn supplied_none() -> ErResult<(), Optional> {
        Err("settings").er_val(|v| (v, None))
    }

    assert!(supplied_none().unwrap_err().top.value.is_none());
}

#[test]
fn supplied_default() {
    let result: ErResult<(), Context<Payload>> = Err("settings").er_val(|path| (path, Payload));
    assert_eq!(result.unwrap_err().top.label, "fallback");
}

#[test]
fn unit_field() {
    #[derive(Er)]
    struct Optional {
        #[er(default)]
        value: Option<()>,
    }

    #[derive(Er)]
    struct Generic<T> {
        #[er(default)]
        value: Option<T>,
    }

    let omitted: ErResult<(), Optional> = None::<()>.er(());
    let generic_omitted: ErResult<(), Generic<u8>> = None::<()>.er(());
    let generic_supplied: ErResult<(), Generic<u8>> = None::<()>.er(7u8);

    assert_eq!(omitted.unwrap_err().top.value, None);
    assert_eq!(generic_omitted.unwrap_err().top.value, None);
    assert_eq!(generic_supplied.unwrap_err().top.value, Some(7));
    assert_eq!(Optional::new(()).value, Some(()));
}

#[test]
fn enum_default_variant() {
    #[derive(Er, PartialEq, Eq)]
    enum EncodeErr {
        #[er(default)]
        Failed(&'static str),
    }

    fn check(bad: bool) -> ErResult<(), EncodeErr> {
        if bad {
            er_bail!("bad input");
        }

        Err(fmt::Error).er("nested failure")?;
        Ok(())
    }

    assert_eq!(check(true).unwrap_err().top, EncodeErr::Failed("bad input"));
    assert_eq!(
        check(false).unwrap_err().top,
        EncodeErr::Failed("nested failure")
    );

    #[derive(Er)]
    enum MixedErr {
        #[expect(dead_code)]
        Other { code: u8, detail: String },
        #[er(default)]
        Failed {
            msg: &'static str,
            #[er(default)]
            retryable: bool,
            #[er(src_location)]
            location: &'static std::panic::Location<'static>,
        },
    }

    let line = line!() + 1;
    let omitted: ErResult<(), MixedErr> = Err(fmt::Error).er("failed");
    let MixedErr::Failed {
        retryable,
        location,
        ..
    } = omitted.unwrap_err().top
    else {
        panic!("expected the default variant");
    };
    assert!(!retryable);
    assert_eq!(location.line(), line);

    #[derive(Er, PartialEq, Eq)]
    enum UnitErr {
        #[er(default)]
        Failed,
    }

    let unit: ErResult<(), UnitErr> = None::<()>.er(());
    assert_eq!(unit.unwrap_err().top, UnitErr::Failed);
}
