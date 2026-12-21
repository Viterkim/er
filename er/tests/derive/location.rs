use er::er_internal::{ErFields, ErFromFields};
use er::*;
use std::{cell::Cell, fmt, panic::Location};

#[derive(Er)]
#[er(fmt = "invalid {value:?} @ {location}")]
struct Located {
    value: String,
    #[er(src_location)]
    location: ErSrcLocation,
}

#[test]
fn constructors() {
    let expected = line!() + 1;
    let err = Located::new("banana");
    assert_eq!(err.location.line(), expected);
    assert!(err.to_string().contains(file!()));

    let expected = line!() + 1;
    let err = <Located as ErFromFields<_, ErFields>>::er_from_fields("banana");
    assert_eq!(err.location.line(), expected);

    let creation_line = line!() + 1;
    let make = || Located::new("banana");
    let err = make();
    assert_eq!(err.location.line(), creation_line);

    #[derive(Er)]
    enum Variant {
        Failed {
            value: u8,
            #[er(src_location)]
            location: ErSrcLocation,
        },
    }

    let expected = line!() + 1;
    let variant = Variant::failed(85);
    let Variant::Failed { location, .. } = variant;
    assert_eq!(location.line(), expected);

    #[derive(Er)]
    struct Empty {
        #[er(src_location)]
        location: &'static Location<'static>,
    }

    let expected = line!() + 1;
    let err = Empty::new();
    assert_eq!(err.location.line(), expected);
    assert!(
        err.to_string()
            .contains(&format!("location: {}", err.location))
    );

    let expected = line!() + 1;
    let err = <Empty as ErFromFields<(), ErFields>>::er_from_fields(());
    assert_eq!(err.location.line(), expected);
}

#[test]
fn only_field() {
    #[derive(Er)]
    enum Lost {
        Here(#[er(src_location)] ErSrcLocation),
    }

    assert!(Lost::here().to_string().contains(file!()));
}

#[test]
fn at() {
    let caller = Location::caller();
    let result = Err::<(), _>(fmt::Error).er::<Located>("banana");
    let report = result.er_at(caller).unwrap_err().er_report();
    assert_eq!(report.matches(" @ ").count(), 2);
    assert!(report.contains(&caller.to_string()));
}

#[test]
fn helpers() {
    fn context(line: &Cell<u32>) -> ErResult<(), Located> {
        line.set(line!() + 1);
        Err(fmt::Error).er(|_| "context")
    }

    fn value(line: &Cell<u32>) -> ErResult<(), Located> {
        let fields = |v: &'static str| v;
        line.set(line!() + 1);
        Err("value").er_val(fields)
    }

    fn borrowed(line: &Cell<u32>) -> ErResult<(), Located> {
        line.set(line!() + 1);
        Err(fmt::Error).er_with(|err| err.to_string())
    }

    fn borrowed_tree(line: &Cell<u32>) -> ErResult<(), Located> {
        let input: ErResult<(), Located> = Err(ErTree::from(Located::new("inner")));
        line.set(line!() + 1);
        input.er_with_tree(|tree| tree.top.value.clone())
    }

    fn all(line: &Cell<u32>) -> ErResult<(), Located> {
        line.set(line!() + 1);
        er_all!(|_| "all", [Err::<(), _>(fmt::Error)]).map(|_| ())
    }

    fn collect(line: &Cell<u32>) -> ErResult<(), Located> {
        let input = [Err::<(), _>(fmt::Error)].into_iter();
        line.set(line!() + 1);
        input.er_collect_until_err(|_| "collect")
    }

    fn collect_all(line: &Cell<u32>) -> ErResult<(), Located> {
        let input = [Err::<(), _>(fmt::Error)].into_iter();
        line.set(line!() + 1);
        input.er_collect_all::<Vec<_>, _>(|_| "all").map(|_| ())
    }

    fn bail(line: &Cell<u32>) -> ErResult<(), Located> {
        line.set(line!() + 1);
        er_bail!(|_| "bail");
    }

    let line = Cell::new(0);
    for make in [
        context,
        value,
        borrowed,
        borrowed_tree,
        all,
        collect,
        collect_all,
        bail,
    ] {
        let err = make(&line).unwrap_err();
        assert_eq!(err.top.location.line(), line.get());
        assert_eq!(err.top.location.file(), file!());

        #[cfg(feature = "src_locations")]
        assert_eq!(err.src_location.unwrap().line(), line.get());
    }

    #[derive(Er)]
    struct Defaulted {
        value: String,
        #[er(src_location)]
        location: ErSrcLocation,
        #[er(default)]
        retries: u32,
    }

    let expected = line!() + 1;
    let defaulted: ErResult<(), Defaulted> = Err("default").er_val(|v| v);
    let defaulted = defaulted.unwrap_err().top;
    assert_eq!(defaulted.location.line(), expected);
    assert_eq!(defaulted.retries, 0);

    let expected = line!() + 1;
    let explicit: ErResult<(), Defaulted> = Err("explicit").er_val(|v| (v, 85));
    let explicit = explicit.unwrap_err().top;
    assert_eq!(explicit.location.line(), expected);
    assert_eq!(explicit.retries, 85);
}
