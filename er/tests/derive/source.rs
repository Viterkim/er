#![allow(non_upper_case_globals)]

use er::*;
use std::{error::Error, fmt, io, marker::PhantomData, rc::Rc, sync::Arc};

#[derive(Er)]
pub struct FileError {
    pub path: String,
    #[er(source)]
    pub cause: io::Error,
}

#[derive(Er)]
#[er(wrap(output = report))]
pub enum CallError<E> {
    Closed,
    Failed(#[er(source)] E),
    Wrapped(#[er(source)] Box<Self>),
    Shared {
        request: u32,
        #[er(source)]
        cause: Arc<E>,
    },
}

#[derive(Er)]
pub struct OptionalError {
    #[er(source, fmt_skip)]
    pub cause: ::core::option::r#Option<Box<dyn Error + Send + Sync>>,
}

#[derive(Er)]
pub struct BorrowedError<'a, const __er_source: usize> {
    pub request: &'a str,
    #[er(source)]
    pub cause: &'a io::Error,
}

#[derive(Er)]
pub struct MutableError<'a, E: ?Sized> {
    #[er(source)]
    pub cause: &'a mut E,
}

pub type Cause = Box<io::Error>;
pub type SharedCause = Arc<io::Error>;
pub type BorrowedCause = &'static MethodSource;
pub type OptionalCause = Option<ErBoxError>;

#[derive(Er)]
pub enum AliasedError {
    Boxed(#[er(source)] ErBoxError),
    File(#[er(source)] Cause),
    Shared(#[er(source)] SharedCause),
    Borrowed(#[er(source)] BorrowedCause),
    Optional(#[er(source)] OptionalCause),
}

#[derive(Er)]
pub struct BoxedError<E: ?Sized> {
    #[er(source)]
    pub cause: ::std::boxed::r#Box<E>,
}

pub type GenericBox<E> = Box<E>;
pub type GenericRc<E> = Rc<E>;
pub type GenericArc<E> = Arc<E>;

#[derive(Er)]
pub enum GenericAliasError<E: ?Sized> {
    Boxed(#[er(source(deref))] GenericBox<E>),
    Shared(#[er(source(deref))] GenericRc<E>),
    Atomic(#[er(source(deref))] GenericArc<E>),
    OptionalBox(#[er(source(deref))] Option<GenericBox<E>>),
    OptionalRc(#[er(source(deref))] Option<GenericRc<E>>),
    OptionalArc(#[er(source(deref))] Option<GenericArc<E>>),
    Wrapped(#[er(source(deref))] Box<Self>),
    OptionalWrapped(#[er(source(deref))] Option<Box<Self>>),
}

#[derive(Er)]
pub struct PointerError<P> {
    #[er(source(deref))]
    pub cause: P,
}

#[derive(Er)]
pub struct OptionalPointerError<P> {
    #[er(source(deref))]
    pub cause: Option<P>,
}

#[derive(Er)]
pub struct MethodSource;
impl MethodSource {
    pub fn __er_as_source(self: &&Self) -> &'static dyn Error {
        panic!("source conversion called an inherent method")
    }
}

#[derive(Er)]
pub struct MethodError {
    #[er(source)]
    pub cause: MethodSource,
}

pub trait __ErAsDynError {}
pub trait __ErAsSource {}

pub struct SourceTag;
impl __ErAsDynError for SourceTag {}
impl __ErAsSource for SourceTag {}

#[derive(Er)]
pub struct BoundError<T: __ErAsDynError>
where
    T: __ErAsSource,
{
    #[er(source)]
    pub cause: io::Error,
    #[er(fmt_skip)]
    pub tag: PhantomData<T>,
}

pub trait LineBound<const N: u32> {}
impl<const N: u32> LineBound<N> for () {}

pub struct LineSource<T, const N: u32>(pub PhantomData<T>);
impl<T: LineBound<N>, const N: u32> fmt::Display for LineSource<T, N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{N}")
    }
}
impl<T: LineBound<N>, const N: u32> fmt::Debug for LineSource<T, N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl<T: LineBound<N> + 'static, const N: u32> Error for LineSource<T, N> {}

macro_rules! line_source {
    ($t:ty) => { LineSource<$t, { line!() }> };
}

#[derive(Er)]
pub enum TypeMacroError<T> {
    First(#[er(source)] line_source!(T)),
    Second(#[er(source)] line_source!(T)),
}

#[test]
pub fn type_macros() {
    let first = TypeMacroError::<()>::First(LineSource(PhantomData));
    let second = TypeMacroError::<()>::Second(LineSource(PhantomData));

    assert_ne!(
        first.source().unwrap().to_string(),
        second.source().unwrap().to_string()
    );
}

#[test]
pub fn sources() {
    for error in [
        &MethodError::new(MethodSource) as &dyn Error,
        &AliasedError::borrowed(&MethodSource),
    ] {
        assert!(
            error
                .source()
                .is_some_and(|cause| cause.is::<MethodSource>())
        );
    }

    let error = FileError::new("katten.txt", io::Error::other("file"));
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    let error = BoundError::<SourceTag>::new(io::Error::other("bound"), PhantomData);
    assert!(ErTree::from(error).er_contains::<io::Error>());

    for error in [
        CallError::failed(io::Error::other("call")),
        CallError::shared(85, Arc::new(io::Error::other("call"))),
    ] {
        assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));
    }
    assert!(CallError::<io::Error>::closed().source().is_none());

    let error = CallError::wrapped(Box::new(CallError::failed(io::Error::other("wrapped"))));
    assert!(CallErrorWrap::from(error).er_find::<io::Error>().is_some());
    assert_eq!(CallError::failed(()).to_string(), "CallError::Failed");

    let request = String::from("katten");
    let cause = io::Error::other("borrowed");
    let error = BorrowedError::<85>::new(&request, &cause);
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    let mut cause = io::Error::other("mutable");
    let error = MutableError::new(&mut cause);
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    let cause: &mut dyn Error = &mut cause;
    let error = MutableError::new(cause);
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    for error in [
        AliasedError::boxed(io::Error::other("boxed")),
        AliasedError::file(Box::new(io::Error::other("file"))),
        AliasedError::shared(Arc::new(io::Error::other("shared"))),
        AliasedError::Optional(Some(Box::new(io::Error::other("optional")))),
    ] {
        assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));
    }
}

#[test]
pub fn source_text() {
    let error = FileError::new("config.toml", io::Error::other("permission denied"));

    assert_eq!(error.to_string(), format!("{error:?}"));

    let report = ErTree::from(error).er_report();
    assert_eq!(report.matches("permission denied").count(), 1);
}

#[test]
pub fn show_in_parent() {
    #[derive(Er)]
    enum Shown<E> {
        Cause(#[er(source, show_in_parent)] E),
    }

    let error = Shown::Cause(io::Error::other("permission denied"));
    let report = ErTree::from(error).er_report();

    assert_eq!(report.matches("permission denied").count(), 2);
}

#[test]
pub fn boxed() {
    let errors: Vec<Box<dyn Error>> = vec![
        Box::new(BoxedError::<io::Error>::new(Box::new(io::Error::other(
            "sized",
        )))),
        Box::new(BoxedError::<dyn Error>::new(io::Error::other("dyn"))),
        Box::new(BoxedError::<dyn Error + Send>::new(
            Box::new(io::Error::other("send")) as Box<dyn Error + Send>,
        )),
        Box::new(BoxedError::<dyn Error + Sync>::new(
            Box::new(io::Error::other("sync")) as Box<dyn Error + Sync>,
        )),
        Box::new(BoxedError::<dyn Error + Send + Sync>::new(
            io::Error::other("both"),
        )),
    ];

    for error in errors {
        assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));
    }
}

#[test]
pub fn generic_aliases() {
    for error in [
        GenericAliasError::<io::Error>::boxed(Box::new(io::Error::other("boxed"))),
        GenericAliasError::shared(Rc::new(io::Error::other("shared"))),
        GenericAliasError::atomic(Arc::new(io::Error::other("atomic"))),
        GenericAliasError::optional_box(Some(Box::new(io::Error::other("optional box")))),
        GenericAliasError::optional_rc(Some(Rc::new(io::Error::other("optional rc")))),
        GenericAliasError::optional_arc(Some(Arc::new(io::Error::other("optional arc")))),
    ] {
        assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));
    }

    let cause: Box<dyn Error + Send + Sync> = Box::new(io::Error::other("dynamic"));
    let error = GenericAliasError::<dyn Error + Send + Sync>::boxed(cause);
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    let error = GenericAliasError::<io::Error>::Wrapped(Box::new(GenericAliasError::boxed(
        Box::new(io::Error::other("wrapped")),
    )));
    assert!(ErTree::from(error).er_contains::<io::Error>());

    let error = GenericAliasError::<io::Error>::OptionalWrapped(Some(Box::new(
        GenericAliasError::boxed(Box::new(io::Error::other("optional wrapped"))),
    )));
    assert!(ErTree::from(error).er_contains::<io::Error>());

    for error in [
        GenericAliasError::<io::Error>::OptionalBox(None),
        GenericAliasError::OptionalRc(None),
        GenericAliasError::OptionalArc(None),
        GenericAliasError::OptionalWrapped(None),
    ] {
        assert!(error.source().is_none());
    }

    let cause = Arc::new(io::Error::other("pointer"));
    let error = PointerError::<Arc<io::Error>>::new(cause.clone());
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    let error = OptionalPointerError::<Arc<io::Error>>::new(Some(cause));
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));

    #[derive(Er)]
    struct BorrowedAlias<'a, E> {
        #[er(source(deref))]
        cause: &'a GenericArc<E>,
    }
    #[derive(Er)]
    struct BoxedIo {
        #[er(source(deref))]
        cause: Box<io::Error>,
    }
    #[derive(Debug)]
    struct Middle(fmt::Error);
    impl fmt::Display for Middle {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("middle error context")
        }
    }
    impl Error for Middle {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }
    impl core::ops::Deref for Middle {
        type Target = fmt::Error;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }
    #[derive(Er)]
    struct BoxedMiddle {
        #[er(source(deref))]
        cause: Box<Middle>,
    }
    #[derive(Er)]
    struct BorrowedMiddle<'a> {
        #[er(source)]
        cause: &'a Middle,
    }
    #[derive(Er)]
    struct DerefBorrowedMiddle<'a> {
        #[er(source(deref))]
        cause: &'a Middle,
    }

    let shared = Arc::new(io::Error::other("borrowed alias"));
    let borrowed = BorrowedAlias::new(&shared);
    assert!(borrowed.source().unwrap().is::<io::Error>());
    assert!(!borrowed.source().unwrap().is::<Arc<io::Error>>());

    let boxed_io = BoxedIo::new(Box::new(io::Error::other("boxed io")));
    assert!(boxed_io.source().unwrap().is::<io::Error>());

    let middle = Middle(fmt::Error);
    let borrowed_middle = BorrowedMiddle::new(&middle);
    assert!(borrowed_middle.source().unwrap().is::<Middle>());
    let deref_borrowed_middle = DerefBorrowedMiddle::new(&middle);
    assert!(deref_borrowed_middle.source().unwrap().is::<fmt::Error>());

    let boxed_middle = BoxedMiddle::new(Box::new(middle));
    assert!(boxed_middle.source().unwrap().is::<Middle>());
    assert_eq!(
        boxed_middle.source().unwrap().to_string(),
        "middle error context"
    );
}

#[test]
pub fn optional() {
    for error in [
        &OptionalError::new(None::<Box<dyn Error + Send + Sync>>) as &dyn Error,
        &AliasedError::Optional(None),
    ] {
        assert!(error.source().is_none());
    }

    let error =
        OptionalError::new(Box::new(io::Error::other("boxed")) as Box<dyn Error + Send + Sync>);
    assert!(error.source().is_some_and(|cause| cause.is::<io::Error>()));
}

#[test]
pub fn custom_trait() {
    trait DriverFailure<T = ()>: Error {}
    impl<T> DriverFailure<T> for io::Error {}

    #[derive(Er)]
    #[er(fmt = "driver failed")]
    struct Driver {
        #[er(source)]
        cause: Box<dyn DriverFailure + Send + Sync>,
    }

    #[derive(Er)]
    #[er(fmt = "driver failed")]
    struct OptionalDriver {
        #[er(source)]
        cause: Option<Arc<dyn DriverFailure + Send + Sync>>,
    }

    #[derive(Er)]
    #[er(fmt = "driver failed")]
    struct GenericDriver<T> {
        #[er(source)]
        cause: Box<dyn DriverFailure<T> + Send + Sync>,
    }

    let error = GenericDriver::<u8>::new(Box::new(io::Error::other("generic driver sentinel"))
        as Box<dyn DriverFailure<u8> + Send + Sync>);
    assert!(error.source().unwrap().is::<io::Error>());

    let cause: Box<dyn DriverFailure + Send + Sync> = Box::new(io::Error::other("driver sentinel"));
    let error = Driver::new(cause);
    assert!(error.source().unwrap().is::<io::Error>());

    let cause: Arc<dyn DriverFailure + Send + Sync> =
        Arc::new(io::Error::other("shared driver sentinel"));
    let error = OptionalDriver::new(Some(cause));
    assert!(error.source().unwrap().is::<io::Error>());
}

#[test]
fn deref_subtrait_alias() {
    trait Driver: Error {}
    impl Driver for fmt::Error {}
    type Cause = Box<dyn Driver>;
    type OptCause = Box<Option<fmt::Error>>;
    type NestedCause = Box<Arc<io::Error>>;

    #[derive(Er)]
    struct Failed(#[er(source(deref))] Cause);

    #[derive(Er)]
    struct OptFailed(#[er(source(deref))] OptCause);

    #[derive(Er)]
    struct NestedFailed(#[er(source(deref))] NestedCause);

    let error = Failed(Box::new(fmt::Error));
    assert!(error.source().unwrap().is::<fmt::Error>());

    let opt = OptFailed(Box::new(Some(fmt::Error)));
    assert!(opt.source().unwrap().is::<fmt::Error>());
    let none = OptFailed(Box::new(None));
    assert!(none.source().is_none());

    let nested = NestedFailed(Box::new(Arc::new(io::Error::other("disk"))));
    assert!(nested.source().unwrap().is::<io::Error>());
}

#[test]
fn reexported_shared_source() {
    mod api {
        pub use er::ErShared;
    }

    #[derive(Er)]
    struct GenericShared<T>(#[er(source)] api::ErShared<T>);

    let error = GenericShared(api::ErShared::new(fmt::Error));
    assert!(error.source().unwrap().is::<fmt::Error>());
}

#[test]
fn unrelated_shared() {
    mod app {
        #[derive(er::Er)]
        pub struct ErShared<T>(pub T);
    }

    #[derive(Er)]
    struct Failed(#[er(source)] app::ErShared<fmt::Error>);

    let error = Failed(app::ErShared(fmt::Error));
    assert!(error.source().unwrap().is::<app::ErShared<fmt::Error>>());
}

#[test]
fn generic_option_alias() {
    type Maybe<T> = Option<T>;

    #[derive(Er)]
    struct Failed<T>(#[er(source)] Maybe<T>);

    let error = Failed(Some(fmt::Error));
    assert!(error.source().unwrap().is::<fmt::Error>());
}

#[test]
fn generic_source_wrapper() {
    #[derive(Er)]
    struct Cause<T>(PhantomData<T>);

    #[derive(Er)]
    struct Failed<T>(#[er(source)] Cause<T>);

    struct Tag;
    let error = Failed(Cause(PhantomData::<Tag>));
    assert!(error.source().unwrap().is::<Cause<Tag>>());
}
