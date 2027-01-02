use crate::ErSnapshot;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
use crate::impls::shared_tree::ErSharedBranch;
#[cfg(er_unsync)]
pub(crate) use alloc::rc::Rc as Shared;
#[cfg(all(not(er_unsync), target_has_atomic = "ptr"))]
pub(crate) use alloc::sync::Arc as Shared;
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{error::Error, panic::Location};
#[cfg(feature = "stack_traces")]
use std::{backtrace::Backtrace, sync::Arc};

/// A Result with your typed error on top.
pub type ErResult<T, E> = Result<T, ErTree<E>>;

/// For a report split for a public boundary, `?` on `ErResult` can fill it.
/// Don't worry about using as a lib. An alias doesn't leak 'er' to your consumer.
pub type ErSplit<T, E> = Result<T, (E, String)>;

/// Finish a closure or async block with an `ErResult`. Use `ErOk::<_, MyErr>(value)` to name its error.
#[allow(non_snake_case)]
pub const fn ErOk<T, E>(value: T) -> ErResult<T, E> {
    Ok(value)
}

/// Share data between errors without copying the value.
#[cfg_attr(not(er_unsync), doc = "Uses Arc, so the target needs pointer atomics.")]
#[cfg_attr(er_unsync, doc = "Uses Rc.")]
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
pub struct ErShared<T: ?Sized> {
    pub value: Shared<T>,
}

/// A shared, cloneable tree you can attach below other errors with `.er()`, `er_add!` or `er_all!`.
///
/// Clones share the same tree, so `.er_add()` and `.er_split()` can't mutate or consume it. Wrap it under your own error first: `shared.er(ctx).er_add(..)`.
///
/// `==` means the same failure (like `ptr_eq`), so state holding one can derive `PartialEq` and `Eq`.
#[cfg_attr(not(er_unsync), doc = "Uses Arc, so the target needs pointer atomics.")]
#[cfg_attr(er_unsync, doc = "Uses Rc.")]
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
#[must_use]
pub struct ErSharedTree<E> {
    pub tree: Shared<ErTree<E>>,
}

/// Where an error entered the tree.
pub type ErSrcLocation = &'static Location<'static>;

/// Your typed top error (`tree.top`) and the errors underneath.
///
/// When you want to panic on failure, call [`.er_unwrap()`](crate::ErPresentationExt::er_unwrap)
/// or [`.er_expect(..)`](crate::ErPresentationExt::er_expect) on the Result.
#[must_use]
pub struct ErTree<E> {
    pub top: E,
    pub src_location: Option<ErSrcLocation>,
    pub sub: ErSubs,
}

/// Everything below an error, in the order it was added. Use it like the `Vec` it holds.
// Not an `Error`, or `.er_add(other.sub)` would box the whole list as one error and `.er_find()` can't see into that.
#[derive(Default)]
pub struct ErSubs {
    pub source: ErSubsSource,
}

/// Sub errors exposed by `Error::source()` on a Wrap with `std_error` and `output = top`.
#[derive(Default)]
pub struct ErSubsSource {
    pub list: ErPrintedSubs,
}

/// Sub errors exposed by `Error::source()` when the Wrap already prints the full report.
#[derive(Default)]
pub struct ErPrintedSubs {
    pub items: Vec<ErSub>,
}

/// A boxed error stored in the tree.
#[cfg(not(er_unsync))]
pub type ErBoxError = Box<dyn Error + Send + Sync + 'static>;

/// A boxed error stored in the tree.
#[cfg(er_unsync)]
pub type ErBoxError = Box<dyn Error + 'static>;

/// The error stored on a branch, either owned or inside a shared tree.
#[repr(transparent)]
pub struct ErValue {
    pub(crate) storage: ErValueStorage,
}

pub(crate) enum ErValueStorage {
    Error(ErBoxError),
    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    Shared(Box<ErSharedBranch>),
}

/// An erased error with its sub errors and saved reports.
#[must_use]
pub struct ErBranch {
    pub error: ErValue,
    pub src_location: Option<ErSrcLocation>,
    /// Sub errors and reports added directly to this branch. Use `.er_sub()` to include entries from the shared tree.
    pub sub: Vec<ErSub>,
}

/// A Result and an Option merged by `.er_flat()`, ready for `.er(..)`.
#[must_use]
pub struct ErFlat<T> {
    pub result: Result<T, Option<ErBranch>>,
}

/// A sub branch or a saved report, in the order it was added.
pub enum ErSub {
    Branch(ErBranch),
    Saved(Box<ErSaved>),
}

#[derive(Clone, Copy)]
pub(crate) struct ErLevel<'a> {
    pub frozen: &'a [ErSub],
    pub local: &'a [ErSub],
}

/// A report you saved with `.er_save()`, printed under the error that saved it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ErSaved {
    pub title: String,
    pub kind: ErSavedKind,
}

/// Notes added to a Result whose error holds a report or a borrowed tree.
#[must_use]
pub struct ErSavedResult<T> {
    pub value: T,
    pub saved: Vec<ErSaved>,
}

/// Content saved with `.er_save()`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ErSavedKind {
    Text(String),
    Snapshot(ErSnapshot),
    #[cfg(feature = "stack_traces")]
    StackTrace(Arc<Backtrace>),
}
