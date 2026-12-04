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
    message = "can't build `{A}` from `{Self}`",
    label = "can't construct the error from this input",
    note = "one value per field, in order, `#[er(default)]` ones at the end can be left out and `#[er(src_location)]` fills itself in",
    note = "fields only go in directly when they're all `Copy + Debug`, like a `&Path`, a number or `()`, a `String` or an `ErShared` isn't, not even inside an `Option`",
    note = "anything else goes in a closure, `|_| (path, user.name())`, it only runs on failure",
    note = "a `pub` struct with private fields has no tuple shorthand. Drop `pub` if the type is module-local, or return a finished error, `|| MyErr::new(..)`",
    note = "the new top is a plain error, not a tree. Save notes after it, `.er(..).er_save(title, report)`"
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
        message = "`.er_save()` can't save a `{Self}`",
        label = "it saves text, a snapshot or a backtrace",
        note = "to save something from inside the error, use `.er_save_with(title, |err| &err.report)`",
        note = "`.er_save()` is for stashing someone else's report, data you want to use later goes on your error as a field"
    )
)]
#[cfg_attr(
    not(feature = "stack_traces"),
    diagnostic::on_unimplemented(
        message = "`.er_save()` can't save a `{Self}`",
        label = "it saves text or a snapshot",
        note = "a `Backtrace` needs er's `stack_traces` feature on in Cargo.toml",
        note = "to save something from inside the error, use `.er_save_with(title, |err| &err.report)`",
        note = "`.er_save()` is for stashing someone else's report, data you want to use later goes on your error as a field"
    )
)]
#[doc(hidden)]
pub trait ErSaveInput {
    fn er_save_into(self, title: String) -> Option<ErSaved>;
}

/// What `.er_save_with()` can borrow from the error.
#[diagnostic::on_unimplemented(
    message = "`.er_save_with()` can't save a `{Self}`",
    label = "borrow the report or snapshot from the error, like `|err| &err.body`"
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
    message = "can't construct `{Self}` from `{Fields}` using field shorthand",
    label = "no matching field shorthand for this input",
    note = "pass struct (or `#[er(default)]` variant) fields in order, like `()`, `path` or `(path, port)`. For another enum variant, build it in the closure",
    note = "field shorthand needs constructors generated by the same version of er",
    note = "a `pub` struct with private fields has no tuple shorthand. Drop `pub` if the type is module-local, or return a finished error, `|| {Self} {{ .. }}`"
)]
#[doc(hidden)]
pub trait ErFromFields<Fields, Form = ErFields>: Sized {
    #[track_caller]
    fn er_from_fields(fields: Fields) -> Self;
}

pub struct ErDefaults<const GIVEN: usize>;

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
    message = "can't build the new top error from what this closure returns",
    label = "the closure has to return fields or a finished error",
    note = "fields in order like `(path, 85)`, or a finished error like `MyErr::new(path)`",
    note = "the closure builds one error, not a tree. Values go on it as fields, `|v| (name, v)`, and notes get saved after, `.er(..).er_save(title, report)`"
)]
pub trait ErFieldsFor<A, Form = ErFields> {}

impl<A: Error> ErFieldsFor<A, ErWhole> for ErFieldInput<A> {}
impl ErFieldsFor<ErTestError, ErFields> for ErFieldInput<()> {}
impl ErFieldsFor<ErMainError, ErFields> for ErFieldInput<()> {}

#[doc(hidden)]
pub trait ErBuildFrom<Fields, Form>: Sized {
    #[track_caller]
    fn er_build_from(fields: Fields) -> Self;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "can't construct `{A}` from this closure",
    label = "the closure takes `&{E}` and returns fields or a finished error",
    note = "a `pub` struct with private fields has no tuple shorthand. Drop `pub` if the type is module-local, or build the error in the closure",
    note = "the new top is a plain error, not a tree. Save notes after it, `.er_save(title, report)`"
)]
pub trait ErWithFields<E: ?Sized, A, Mode>: for<'a> FnOnce(&'a E) -> Self::Input {
    type Input;

    #[track_caller]
    fn er_with_fields(self, error: &E) -> A;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "can't construct `{A}` from this closure",
    label = "the closure takes `&mut {E}` and returns fields or a finished error",
    note = "a `pub` struct with private fields has no tuple shorthand. Drop `pub` if the type is module-local, or build the error in the closure",
    note = "the new top is a plain error, not a tree. Save notes after it, `.er_save(title, report)`"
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
        message = "the top of `{Self}` can't go below another error",
        label = "needs to own its data and be safe across threads",
        note = "if it holds an `Rc` or a `RefCell`, use er-unsync, it keeps errors on one thread",
        note = "if it borrows something like a `&str`, store a `String` or a `&'static str` instead"
    )
)]
#[cfg_attr(
    er_unsync,
    diagnostic::on_unimplemented(
        message = "the top of `{Self}` can't go below another error",
        label = "has to own its data",
        note = "if it borrows something like a `&str`, store a `String` or a `&'static str` instead"
    )
)]
pub trait ErTreeContext<Mode> {
    type Fields;

    #[track_caller]
    fn with_top<A: Error + 'static>(self, error: A) -> ErTree<A>;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "can't construct `{A}` from this closure",
    label = "the closure takes `{E}` and returns fields or a finished error",
    note = "a `pub` struct with private fields has no tuple shorthand. Drop `pub` if the type is module-local, or build the error in the closure",
    note = "the new top is a plain error, not a tree. Save notes after it, `.er_save(title, report)`"
)]
pub trait ErValFields<E, A, Mode>: FnOnce(E) -> Self::Input {
    type Input;

    #[track_caller]
    fn er_val_fields(self, value: E) -> A;
}

#[doc(hidden)]
pub trait ErTestInput<Input = ()>: Sized {
    #[track_caller]
    fn into_er_test_failure(self) -> ErTestFailure;
}

// Test failures are inputs too, but IntoErBranch would overlap their From<Self>.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't an error, so er can't put it in the tree",
    label = "this has to be an error",
    note = "put a plain value like `Err(85)` on your own error with `.er_val(|v| v)`, or make it an error with `#[derive(Er)]`"
)]
#[doc(hidden)]
pub trait ErInput<Input = ()> {
    const PLAIN: bool = false;
    type Error: ?Sized;

    fn er_input_error(&self) -> &Self::Error;

    #[track_caller]
    fn into_er_input(self) -> ErBranch;
}

#[diagnostic::on_unimplemented(
    message = "can't mutably borrow the error inside `{Self}`",
    label = "this error can't be mutated in place",
    note = "a shared tree (`ErSharedTree`) or an erased branch (`ErBranch`) can't hand out `&mut`, read it with `.er_with()` instead"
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
    message = "can't add a `{Self}` as a sub error",
    label = "needs an error, a tree, or a Result or Option of one",
    note = "turn a plain value like `Err(85)` into your own error first with `.er_val(|v| v)`"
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
