//! er's plumbing: how it prints, and the markers and traits that let `.er()` and the macros pick the right impl.
//! Generated code and er's own impls use these, nothing else should.
#[cfg(feature = "macros")]
use crate::IntoErTree;
use crate::{
    ErBranch, ErMainError, ErSaved, ErSnapshotRow, ErSrcLocation, ErSub, ErTestError,
    ErTestFailure, ErTree, IntoErBranch,
};
use alloc::string::String;
#[cfg(feature = "src_locations")]
use core::panic::Location;
use core::{error::Error, marker::PhantomData};

/// Prints a whole report without knowing the top's type, so every error type shares one copy of the printing code.
pub struct InternalReport<'a> {
    pub top: &'a (dyn Error + 'static),
    pub sub: &'a [ErSub],
    /// Reports saved on the Result holding the tree, printed after the tree's own.
    pub extra: &'a [&'a [ErSaved]],
    pub src_location: Option<ErSrcLocation>,
}
impl<'a> InternalReport<'a> {
    #[inline]
    pub fn new<E: ErReportError<Input>, Input>(tree: &'a ErTree<E>) -> Self {
        Self {
            top: tree.top.as_error(),
            sub: &tree.sub,
            extra: &[],
            src_location: tree.src_location,
        }
    }
}

#[inline]
#[cfg_attr(feature = "src_locations", track_caller)]
pub fn caller_location() -> Option<ErSrcLocation> {
    #[cfg(feature = "src_locations")]
    return Some(Location::caller());
    #[cfg(not(feature = "src_locations"))]
    None
}

/// Prints the whole saved report.
pub struct InternalSnapshotReportRef<'a> {
    pub rows: &'a [ErSnapshotRow],
    /// Reports saved on the Result holding the snapshot, printed after the snapshot's own.
    pub extra: &'a [&'a [ErSaved]],
}

/// How `.er()` and the aggregation macros make the top error.
#[diagnostic::on_unimplemented(
    message = "use your error's fields here, or a closure that builds it",
    label = "`|_| (path, 85)` gives fields, `|| MyErr::Network` gives a finished error",
    note = "you can use fields without a closure when they're all `Copy + Debug`",
    note = "a `pub` struct with private fields has no field shorthand, use `||` with a finished error",
    note = "save reports after it with `.er(..).er_save(title, report)`, not inside the closure"
)]
#[doc(hidden)]
pub trait ErMake<A, Mode> {
    /// Build the error in a cold call when it has drop glue, like a String field. Building those in every caller slows
    /// down the calls that succeed. Plain data built in place is faster on failure and no slower on success.
    const COLD: bool = true;

    #[track_caller]
    fn er_make(self) -> A;
}

/// Whether `.er()` should build this error in a cold call, see `ErMake::COLD`.
#[inline(always)]
pub const fn er_make_cold<A, Mode, M: ErMake<A, Mode>>(_: &M) -> bool {
    M::COLD
}

/// What `.er_save()` takes.
#[cfg_attr(
    feature = "stack_traces",
    diagnostic::on_unimplemented(
        message = "use text, a snapshot or a backtrace in `.er_save()`, not `{Self}`",
        label = "for a report inside the error, use `.er_save_with(title, |err| &err.report)`",
        note = "your own data should be a field on your error, not an `.er_save()`"
    )
)]
#[cfg_attr(
    not(feature = "stack_traces"),
    diagnostic::on_unimplemented(
        message = "use text or a snapshot in `.er_save()`, not `{Self}`",
        label = "for a report inside the error, use `.er_save_with(title, |err| &err.report)`",
        note = "turn on er's `stack_traces` feature for a `Backtrace`",
        note = "your own data should be a field on your error, not an `.er_save()`"
    )
)]
#[doc(hidden)]
pub trait ErSaveInput {
    fn er_save_into(self, title: String) -> Option<ErSaved>;
}

/// What `.er_save_with()` can borrow from the error.
#[diagnostic::on_unimplemented(
    message = "use a borrowed report or snapshot in `.er_save_with()`, not `{Self}`",
    label = "borrow it from the error, like `|err| &err.body`"
)]
#[doc(hidden)]
pub trait ErSaveRef {
    fn er_save_ref(&self, title: String) -> Option<ErSaved>;
}

pub struct ErReady;

/// Build the new top error from the fields returned by the closure.
pub struct ErFields;

/// `#[derive(Er)]` implements this so `.er(|_| fields)` can build an error from the closure's fields.
/// `Form` is [`ErFields`] when you supply every field or `ErDefaults<GIVEN>` when you leave out
/// `#[er(default)]` fields from the end, `GIVEN` is how many of them you did give.
#[diagnostic::on_unimplemented(
    message = "use the fields of `{Self}` in order, not `{Fields}`",
    label = "like `(path, port)`, leave out `#[er(src_location)]` and trailing `#[er(default)]` fields",
    note = "for another enum variant, or a `pub` struct with private fields, use a finished error",
    note = "field shorthand only works with constructors from the same er version"
)]
#[doc(hidden)]
pub trait ErFromFields<Fields, Form = ErFields>: Sized {
    #[track_caller]
    fn er_from_fields(fields: Fields) -> Self;
}

pub struct ErDefaults<const GIVEN: usize>;

/// `ErFields` or `ErDefaults` plus how each default `Option` field got filled.
pub struct ErVia<Form, Modes>(PhantomData<(Form, Modes)>);

/// The `Option` field got something its inner type takes, like `&Path` for `Option<PathBuf>`.
pub struct ErSomeValue;

/// The `Option` field got a whole `Option`.
pub struct ErWholeOption;

// std's `Into<Option<T>>` only takes a `T`, this lets a default `Option<PathBuf>` take a `&Path` too.
#[doc(hidden)]
pub trait ErOptionField<T, Mode> {
    fn er_option(self) -> Option<T>;
}

pub struct ErWhole;

pub struct ErWithSaves;

pub struct ErSavedTree;

pub struct ErSavedSnapshot;

pub struct ErBoxedInput;

pub struct ErPoisonInput;

pub struct ErOptionInput<Input = ()>(PhantomData<Input>);

pub struct ErLineInput<Input = ()>(PhantomData<Input>);

/// Borrow the error at the top of a tree or beside a report.
pub trait ErReportError<Input>: 'static {
    fn as_error(&self) -> &(dyn Error + 'static);
}

pub struct ErWithReport<Input = ()>(PhantomData<Input>);

// The runtime knows whether sharing exists, including er-unsync on targets without atomics.
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __er_if_shared {
    ($($item:item)*) => { $($item)* };
}

#[cfg(not(any(er_unsync, target_has_atomic = "ptr")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __er_if_shared {
    ($($item:item)*) => {};
}

/// What can sit next to an error as its report, a `String` or an `Option<String>`.
#[doc(hidden)]
pub trait ErReportText: ErSaveInput {
    fn er_report_str(&self) -> Option<&str>;

    fn into_er_report_string(self) -> Option<String>;
}

#[doc(hidden)]
pub trait ErForm {}

#[doc(hidden)]
pub trait ErValueForm {}

// Start inference from the value a closure returned. Looking up an unknown error type
// by its fields alone leaves Rust guessing even when the value is already a finished error.
pub struct ErFieldInput<P>(PhantomData<P>);
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return your error's fields or a finished error from this closure",
    label = "like `(path, 85)` or `MyErr::new(path)`",
    note = "save reports after it with `.er(..).er_save(title, report)`, not inside the closure"
)]
pub trait ErFieldsFor<A, Form = ErFields> {}

impl<A: Error> ErFieldsFor<A, ErWhole> for ErFieldInput<A> {}
impl ErFieldsFor<ErTestError, ErFields> for ErFieldInput<()> {}
impl ErFieldsFor<ErMainError, ErFields> for ErFieldInput<()> {}

// Shows up next to `ErFieldsFor` when a closure returns the wrong fields.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "use the fields of `{Self}` in order, not `{Fields}`",
    label = "or return a finished error",
    note = "for another enum variant, or a `pub` struct with private fields, use a finished error"
)]
pub trait ErBuildFrom<Fields, Form>: Sized {
    #[track_caller]
    fn er_build_from(fields: Fields) -> Self;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return the fields of `{A}` or a finished error from this closure",
    label = "the closure gets `&{E}`",
    note = "a `pub` struct with private fields has no field shorthand, return a finished error",
    note = "save reports after it with `.er_save(title, report)`, not inside the closure"
)]
pub trait ErWithFields<E: ?Sized, A, Mode>: for<'a> FnOnce(&'a E) -> Self::Input {
    type Input;

    #[track_caller]
    fn er_with_fields(self, error: &E) -> A;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return the fields of `{A}` or a finished error from this closure",
    label = "the closure gets `&mut {E}`",
    note = "a `pub` struct with private fields has no field shorthand, return a finished error",
    note = "save reports after it with `.er_save(title, report)`, not inside the closure"
)]
pub trait ErWithMutFields<E: ?Sized, A, Mode>: for<'a> FnOnce(&'a mut E) -> Self::Input {
    type Input;

    #[track_caller]
    fn er_with_mut_fields(self, error: &mut E) -> A;
}

#[doc(hidden)]
#[cfg_attr(
    not(er_unsync),
    diagnostic::on_unimplemented(
        message = "`{Self}` should own its data and be `Send + Sync` to go below another error",
        label = "use owned data, like a `String` instead of a `&str`",
        note = "use er-unsync if it holds an `Rc` or a `RefCell`"
    )
)]
#[cfg_attr(
    er_unsync,
    diagnostic::on_unimplemented(
        message = "`{Self}` should own its data to go below another error",
        label = "use owned data, like a `String` instead of a `&str`"
    )
)]
pub trait ErTreeContext<Mode> {
    type Fields;

    #[track_caller]
    fn with_top<A: Error + 'static>(self, error: A) -> ErTree<A>;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return the fields of `{A}` or a finished error from this closure",
    label = "the closure gets `{E}`",
    note = "a `pub` struct with private fields has no field shorthand, return a finished error",
    note = "save reports after it with `.er_save(title, report)`, not inside the closure"
)]
pub trait ErValFields<E, A, Mode>: FnOnce(E) -> Self::Input {
    type Input;

    #[track_caller]
    fn er_val_fields(self, value: E) -> A;
}

#[diagnostic::on_unimplemented(
    message = "use `.er(())?` for ErMain, not just `?`",
    label = "use `.er(())?` for ErMain, not just `?`"
)]
#[doc(hidden)]
pub trait ErMainInput<E>: ErMainSource {
    #[track_caller]
    fn into_main_tree(self) -> ErTree<E>;
}

#[doc(hidden)]
pub trait ErMainSource {}

#[doc(hidden)]
pub trait ErTestInput<Input = ()>: Sized {
    #[track_caller]
    fn into_er_test_failure(self) -> ErTestFailure;
}

// Test failures are inputs too, but IntoErBranch would overlap their From<Self>.
#[diagnostic::on_unimplemented(
    message = "use `.er_val(|v| v)` for `{Self}`, it isn't an error",
    label = "or `#[derive(Er)]` your own type"
)]
#[doc(hidden)]
pub trait ErInput<Input = ()> {
    const PLAIN: bool = false;
    const UNLOCKS: bool = false;
    type Error: ?Sized;

    fn er_input_error(&self) -> &Self::Error;

    #[track_caller]
    fn into_er_input(self) -> ErBranch;
}

#[diagnostic::on_unimplemented(
    message = "use `.er_with()` on `{Self}`, not `.er_with_mut()`",
    label = "a shared tree or a branch can't hand out `&mut`"
)]
#[doc(hidden)]
pub trait ErInputMut<Input = ()>: IntoErBranch<Input> {
    fn er_input_error_mut(&mut self) -> &mut Self::Error;
}

#[cfg(feature = "macros")]
pub struct ErBailRoot<P, Kind>(pub P, pub PhantomData<Kind>);

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailTestTop<Mode, Tag = u8> {
    #[track_caller]
    fn into_test_branch(self, tag: Tag) -> ErBranch;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailBranches<P, T, Mode>: Sized {
    type Top;

    #[track_caller]
    fn prepare(self, top: P) -> (PhantomData<T>, ErTree<Self::Top>);
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailTree<T> {
    #[track_caller]
    fn finish(self, target: PhantomData<T>) -> T;
}

/// What `er_bail!` can hand back, a tree, a Wrap or the `(Error, String)` pair, and the error it builds for it.
#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailTarget {
    type Error;
}
#[cfg(feature = "macros")]
impl<T: IntoErTree> ErBailTarget for T {
    type Error = T::Error;
}
#[cfg(feature = "macros")]
impl<E: Error + 'static> ErBailTarget for (E, String) {
    type Error = E;
}

#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "use your error's fields in order or a finished error in `er_bail!`, not `{Self}`",
    label = "like `er_bail!((path, port))`, leave out `#[er(src_location)]` and trailing `#[er(default)]` fields",
    note = "a foreign error goes below yours, `er_bail!((path, port), error)`",
    note = "a field without `Debug` should go in a closure, `er_bail!(|_| (path, token))`",
    note = "a `pub` struct with private fields has no field shorthand, use a finished error"
)]
#[doc(hidden)]
pub trait ErBail<T, Mode> {
    #[track_caller]
    fn er_bail(self) -> T;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailFields<T, Mode> {
    #[track_caller]
    fn er_bail_fields(self) -> T;
}

#[cfg(feature = "macros")]
#[inline]
// FnOnce lets the closure update a captured value and return a borrow of it.
pub fn factory<P>(make: impl FnOnce(()) -> P) -> impl FnOnce(()) -> P {
    make
}

#[cfg(feature = "macros")]
#[inline]
pub fn ready_factory<P>(make: impl FnOnce() -> P) -> impl FnOnce() -> P {
    make
}

#[cfg(feature = "macros")]
// Keep method lookup on this version of Er when the caller has two versions in scope.
pub struct ErNew<T>(pub T);

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErNewPass<P>: Sized {
    fn __er_tree(self) -> Self {
        self
    }

    fn __er_factory(self) -> Self {
        self
    }

    fn __er_bail_root(self) -> ErBailRoot<P, ErFields>;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErAddReady<Input> {
    type Error;

    #[track_caller]
    fn __er_add_ready(self) -> ErTree<Self::Error>;

    #[track_caller]
    fn __er_add_items<I, Mode>(
        self,
        tag: impl ErAggregateAdd<I, Mode>,
        items: I,
    ) -> ErTree<Self::Error>
    where
        Self: Sized,
    {
        let mut tree = self.__er_add_ready();
        tag.add(&mut tree.sub, items);
        tree
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErReadyTree {
    type Top;

    #[track_caller]
    fn into_ready_tree(self) -> ErTree<Self::Top>;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErNewFields<E, Form>: Sized {
    #[track_caller]
    fn __er_finish(self) -> ErTree<E>;
}

#[diagnostic::on_unimplemented(
    message = "use an error or a Result of one as a sub error, not `{Self}`",
    label = "trees and Options of them work too",
    note = "put a plain value like `Err(85)` on your own error first with `.er_val(|v| v)`"
)]
#[doc(hidden)]
pub trait ErAllItem<Mode> {
    type Ok;
    const ALWAYS_ERROR: bool = false;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch>;
}

pub struct ErAllResult;
pub struct ErAllOption;

pub use crate::wrapped::ErWrappedItem;
#[cfg(feature = "macros")]
pub use crate::wrapped::{
    ErAggregateAdd, ErAggregateItem, ErAssertInput, ErBailValue, ErMacroItem, ErWrappedFallback,
};

pub struct ErTestUnit;
