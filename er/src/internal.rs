//! The stuff the derive and er's own impls need to work, don't use it yourself.
#[cfg(feature = "macros")]
use crate::IntoErTree;
use crate::{
    ErBranch, ErMainError, ErSaved, ErSnapshotRow, ErSrcLocation, ErSub, ErTestError,
    ErTestFailure, ErTree, IntoErBranch,
};
pub use alloc::boxed::Box;
use alloc::string::String;
#[cfg(feature = "macros")]
use alloc::vec::Vec;
#[cfg(feature = "src_locations")]
use core::panic::Location;
use core::{any::type_name, error::Error, marker::PhantomData};

pub fn report_or_name<E>(report: String) -> String {
    if report.trim_start().is_empty() {
        type_name::<E>().into()
    } else {
        report
    }
}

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
    message = "use your error's fields in order, not `{Self}`",
    label = "use `|_|` for fields, like `.er(|_| (path, user.name()))`, and `||` for a whole error, like `.er(|| MyErr::new(path, 85))`",
    note = "a `PathBuf` or `String` you own is `.er(&path)`",
    note = "an empty struct is just `.er(())`, and for an enum you can use the variant's lowercase function, like `.er(MyErr::not_found)` or `.er(|| MyErr::bad_port(85))`",
    note = "you can skip the closure for `Copy + Debug` values that convert to the field types",
    note = "use `.er_save(title, report)` on the Result or tree, not inside the closure"
)]
#[doc(hidden)]
pub trait ErMake<A, Mode> {
    /// Errors holding something like a String get built out of line, so the calls that succeed stay fast.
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
        label = "for a report inside the error, use `.er_save_with(title, |err| &err.report)` on the Result",
        note = "your own data should be a field on your error, not an `.er_save()`"
    )
)]
#[cfg_attr(
    not(feature = "stack_traces"),
    diagnostic::on_unimplemented(
        message = "use text or a snapshot in `.er_save()`, not `{Self}`",
        label = "for a report inside the error, use `.er_save_with(title, |err| &err.report)` on the Result",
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

/// `#[derive(Er)]` implements this so `.er(|_| (path, port))` can build your error from the fields.
#[diagnostic::on_unimplemented(
    message = "use the fields of `{Self}` in order, not `{Fields}`",
    label = "like `(path, port)`, leave out `#[er(src_location)]` and trailing `#[er(default)]` fields",
    note = "for another enum variant, use a finished error",
    note = "field shorthand only works with constructors from the same er version"
)]
#[doc(hidden)]
pub trait ErFromFields<Fields, Form = ErFields>: Sized {
    #[track_caller]
    fn er_from_fields(fields: Fields) -> Self;
}

pub struct ErDefaults<const GIVEN: usize>;

pub struct ErVia<Form, Modes>(PhantomData<(Form, Modes)>);

pub struct ErSomeValue;

pub struct ErWholeOption;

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

// Infer from what the closure returned, looking the error up by its fields alone leaves Rust guessing.
pub struct ErFieldInput<P>(PhantomData<P>);
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return your error's fields in order, or a finished error from this closure",
    label = "like `(path, 85)` or `MyErr::new(path, 85)`",
    note = "use `.er_save(title, report)` on the Result or tree, not inside the closure"
)]
pub trait ErFieldsFor<A, Form = ErFields> {}

#[diagnostic::do_not_recommend]
impl<A: Error> ErFieldsFor<A, ErWhole> for ErFieldInput<A> {}
impl ErFieldsFor<ErTestError, ErFields> for ErFieldInput<()> {}
impl ErFieldsFor<ErMainError, ErFields> for ErFieldInput<()> {}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "use the fields of `{Self}` in order, not `{Fields}`",
    label = "or return a finished error",
    note = "for another enum variant, use a finished error"
)]
pub trait ErBuildFrom<Fields, Form>: Sized {
    #[track_caller]
    fn er_build_from(fields: Fields) -> Self;
}

#[doc(hidden)]
pub trait ErIntoError<A, Form> {
    #[track_caller]
    fn er_into_error(self) -> A;
}

// The bound on Fields is what lets you write `.er_with::<MyErr>(..)` and leave the rest to rustc.
#[doc(hidden)]
pub trait ErWithFields<E: ?Sized>: for<'a> FnOnce(&'a E) -> Self::Fields {
    type Fields;
}

#[doc(hidden)]
pub trait ErWithMutFields<E: ?Sized>: for<'a> FnOnce(&'a mut E) -> Self::Fields {
    type Fields;
}

#[doc(hidden)]
pub trait ErValFields<E>: FnOnce(E) -> Self::Fields {
    type Fields;
}

#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "return your error's fields in order, or a finished error",
    label = "like `(path, 85)` or `MyErr::new(path, 85)`"
)]
pub trait ErTreeContext<E, A, Mode> {
    #[track_caller]
    fn with_top(self, tree: ErTree<E>) -> ErTree<A>;
}

/// What you can use a bare `?` on in a function with an ErResult, your own error or a boxed tree of it.
#[diagnostic::on_unimplemented(
    message = "you need `.er(..)` before the `?` here",
    label = "use `.er(())?`, or your error's fields like `.er(path)?`"
)]
#[doc(hidden)]
pub trait ErTreeInput<E>: ErTreeSource {
    #[track_caller]
    fn into_tree_input(self) -> ErTree<E>;
}

/// You get E0119 without this one, because core already has a `From<ErTree>` for `ErTree`.
#[diagnostic::on_unimplemented(
    message = "you need `.er(..)` before the `?` here",
    label = "use `.er(())?`, or your error's fields like `.er(path)?`"
)]
#[doc(hidden)]
pub trait ErTreeSource {}

#[diagnostic::on_unimplemented(
    message = "use `.er(())?` for ErMain, not just `?`",
    label = "use `.er(())?`, or your error's fields like `.er(path)?`"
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
#[cfg_attr(
    not(er_unsync),
    diagnostic::on_unimplemented(
        message = "er can't add context to `{Self}`",
        label = "use `.er_val(|v| v)` if it's a value like `Err(85)`, or `#[derive(Er)]` your own type",
        note = "if it's an `ErTree`, its top isn't `Send + Sync`, or it comes from another version of er (`cargo tree -d` shows you). Don't `.er_val()` it, you'd lose what's below",
        note = "for your user's `E`, see `er_lib_callback!`",
        note = "an error should own its data and be `Send + Sync`, so use `Arc` instead of `Rc` (or er-unsync)"
    )
)]
#[cfg_attr(
    er_unsync,
    diagnostic::on_unimplemented(
        message = "er can't add context to `{Self}`",
        label = "use `.er_val(|v| v)` if it's a value like `Err(85)`, or `#[derive(Er)]` your own type",
        note = "if it's an `ErTree`, its top doesn't own its data, or it comes from another version of er (`cargo tree -d` shows you). Don't `.er_val()` it, you'd lose what's below",
        note = "for your user's `E`, see `er_lib_callback!`",
        note = "an error should own its data, like a `String` instead of a `&str`"
    )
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
    note = "a field without `Debug` should go in a closure, `er_bail!(|_| (path, token))`"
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

// Keep method lookup on this version of Er when the caller has two versions in scope.
#[cfg(feature = "macros")]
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

    fn __er_assert_top<Top: ?Sized>(&self) -> PhantomData<Top> {
        PhantomData
    }

    fn __er_bail_root(self) -> ErBailRoot<P, ErFields>;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "use an existing error or tree here",
    label = "use `.er(..)` on a Result or `er_new!(\"missing\", [cause])` for fields"
)]
pub trait ErAddReady<Input> {
    type Output;

    #[track_caller]
    fn __er_add_ready(self) -> Self::Output;
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErAddParts {
    type Rest: ErAddRest;

    fn split(self) -> (Vec<ErSub>, Self::Rest);
}
#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErAddRest {
    type Whole;

    fn join(self, sub: Vec<ErSub>) -> Self::Whole;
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
    label = "`None` needs an error, like `find_user(id).er::<UserErr>(id)`",
    note = "if this is a `result.err()`, pass the whole `result`. With `.er(..)` on it you lose the error",
    note = "an `Option<Result<..>>` needs `.er_flat()` before the `.er(..)`",
    note = "for `Err(85)`, put the value on your own error first, like `status.er_val(StatusErr::new)`"
)]
#[doc(hidden)]
pub trait ErAllItem<Mode> {
    type Ok;
    const ALWAYS_ERROR: bool = false;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch>;
}

pub struct ErAllResult;

pub use crate::wrapped::ErWrappedItem;
#[cfg(feature = "macros")]
pub use crate::wrapped::{
    ErAggregateAdd, ErAggregateItem, ErAssertInput, ErBailValue, ErMacroItem, ErWrappedFallback,
};

pub struct ErTestUnit;
