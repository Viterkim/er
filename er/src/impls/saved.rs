use crate::impls::error::report_string;
use crate::impls::presentation::report::ReportBuffer;
use crate::render::LineWriter;
#[cfg(feature = "stack_traces")]
use crate::render::not_yours;

use crate::impls::saved;
use crate::impls::snapshot::TraceCache;
use crate::{
    ErBoxError, ErBranch, ErErrorExt, ErInputMut, ErPresentationExt, ErReady, ErReportText,
    ErResult, ErResultSaveExt, ErSaveExt, ErSaveInput, ErSaveRef, ErSaved, ErSavedKind,
    ErSavedResult, ErSavedSnapshot, ErSavedTree, ErSnapshot, ErTree, ErWithReport, ErWithSaves,
    InternalReport, IntoErBranch, IntoErSnapshot, IntoErTree,
};
use crate::{ErBoxedInput, ErReportError};
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
use crate::{ErShareReportExt, ErShared, ErSharedTree};
use crate::{ErSnapshotRow, ErSub, ErTestFailure};
use alloc::borrow::Cow;
#[cfg(feature = "stack_traces")]
use alloc::string::ToString;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::{borrow::ToOwned, boxed::Box, rc::Rc, string::String, vec::Vec};
use core::{
    any::type_name,
    error::Error,
    fmt::{self, Write as _},
    hash::{Hash, Hasher},
    ops::Deref,
};
#[cfg(feature = "stack_traces")]
use std::{backtrace::Backtrace, path};

pub fn push_save(sub: &mut Vec<ErSub>, save: Option<ErSaved>) {
    if let Some(save) = save {
        let item = ErSub::Saved(Box::new(save));
        if sub.capacity() == 0 {
            *sub = alloc::vec![item];
        } else {
            sub.push(item);
        }
    }
}

pub fn append_saves(sub: &mut Vec<ErSub>, saves: Vec<ErSaved>) {
    if !saves.is_empty() {
        sub.reserve_exact(saves.len());
        sub.extend(saves.into_iter().map(|save| ErSub::Saved(Box::new(save))));
    }
}

impl fmt::Display for ErSaved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "---- Saved: {} ----", self.title)?;

        let mut text = String::new();
        let mut buffer = ReportBuffer {
            text: &mut text,
            location_bytes: 0,
        };
        write!(LineWriter::indent(&mut buffer, ""), "{}", self.kind)?;
        formatter.write_str(&text)
    }
}
impl fmt::Display for ErSavedKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.write_str(text),
            Self::Snapshot(snapshot) => fmt::Display::fmt(&snapshot.internal_report(), formatter),
            #[cfg(feature = "stack_traces")]
            Self::StackTrace(trace) => fmt::Display::fmt(&ShortTrace(trace), formatter),
        }
    }
}
impl PartialEq for ErSavedKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(this), Self::Text(other)) => this == other,
            (Self::Snapshot(this), Self::Snapshot(other)) => this == other,
            #[cfg(feature = "stack_traces")]
            (Self::StackTrace(this), Self::StackTrace(other)) => Arc::ptr_eq(this, other),
            _ => false,
        }
    }
}
impl Eq for ErSavedKind {}
impl Hash for ErSavedKind {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Text(text) => {
                state.write_u8(0);
                text.hash(state);
            }
            Self::Snapshot(snapshot) => {
                state.write_u8(1);
                snapshot.hash(state);
            }
            #[cfg(feature = "stack_traces")]
            Self::StackTrace(trace) => {
                state.write_u8(2);
                Arc::as_ptr(trace).hash(state);
            }
        }
    }
}

impl From<String> for ErSavedKind {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}
impl From<&str> for ErSavedKind {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}
impl From<&String> for ErSavedKind {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}
impl From<Cow<'_, str>> for ErSavedKind {
    fn from(text: Cow<'_, str>) -> Self {
        Self::Text(text.into_owned())
    }
}
impl From<&Cow<'_, str>> for ErSavedKind {
    fn from(text: &Cow<'_, str>) -> Self {
        Self::Text(String::from(&**text))
    }
}
impl From<ErSnapshot> for ErSavedKind {
    fn from(mut snapshot: ErSnapshot) -> Self {
        limit_snapshot_in_place(&mut snapshot, SNAPSHOT_LEVELS - 1);
        Self::Snapshot(snapshot)
    }
}
impl From<&ErSnapshot> for ErSavedKind {
    fn from(snapshot: &ErSnapshot) -> Self {
        let mut copy = snapshot.clone();
        limit_snapshot_in_place(&mut copy, SNAPSHOT_LEVELS - 1);
        Self::Snapshot(copy)
    }
}
#[cfg(feature = "stack_traces")]
impl From<Backtrace> for ErSavedKind {
    fn from(trace: Backtrace) -> Self {
        Self::StackTrace(Arc::new(trace))
    }
}
#[cfg(feature = "stack_traces")]
impl From<Arc<Backtrace>> for ErSavedKind {
    fn from(trace: Arc<Backtrace>) -> Self {
        Self::StackTrace(trace)
    }
}

macro_rules! save_one {
    ($($ty:ty),*) => {
        $(
            impl ErSaveInput for $ty {
                fn er_save_into(self, title: String) -> Option<ErSaved> {
                    Some(ErSaved {
                        title,
                        kind: self.into(),
                    })
                }
            }
        )*
    };
}
save_one!(String, Cow<'_, str>, ErSnapshot);

macro_rules! save_reference {
    ($($ty:ty),*) => {
        save_one!($(&$ty),*);

        $(
            impl ErSaveInput for &&$ty {
                fn er_save_into(self, title: String) -> Option<ErSaved> {
                    (*self).er_save_into(title)
                }
            }
        )*
    };
}
save_reference!(str, String, Cow<'_, str>, ErSnapshot);
#[cfg(feature = "stack_traces")]
save_one!(Backtrace, Arc<Backtrace>);

impl<T: ErSaveInput> ErSaveInput for Option<T> {
    fn er_save_into(self, title: String) -> Option<ErSaved> {
        self.and_then(|item| item.er_save_into(title))
    }
}
impl<'a, T> ErSaveInput for &'a Option<T>
where
    &'a T: ErSaveInput,
{
    fn er_save_into(self, title: String) -> Option<ErSaved> {
        self.as_ref().and_then(|item| item.er_save_into(title))
    }
}
impl ErSaveRef for str {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        self.er_save_into(title)
    }
}
impl ErSaveRef for String {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        self.as_str().er_save_into(title)
    }
}
impl ErSaveRef for Cow<'_, str> {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        self.er_save_into(title)
    }
}
impl ErSaveRef for ErSnapshot {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        self.er_save_into(title)
    }
}
#[cfg(feature = "stack_traces")]
impl ErSaveRef for Arc<Backtrace> {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        Arc::clone(self).er_save_into(title)
    }
}
impl<T: ErSaveRef> ErSaveRef for Option<T> {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        self.as_ref().and_then(|item| item.er_save_ref(title))
    }
}
impl<T: ErSaveRef + ?Sized> ErSaveRef for &T {
    fn er_save_ref(&self, title: String) -> Option<ErSaved> {
        (*self).er_save_ref(title)
    }
}

#[diagnostic::do_not_recommend]
impl<F: FnOnce() -> T, T: ErSaveInput> ErSaveInput for F {
    fn er_save_into(self, title: String) -> Option<ErSaved> {
        self().er_save_into(title)
    }
}

#[doc(hidden)]
pub trait ErSaveFailure<Mode>: Sized {
    type Output;
    #[track_caller]
    fn save_failure(self, save: Option<ErSaved>) -> Self::Output;

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn save_value(self, title: impl Into<String>, saved: impl ErSaveInput) -> Self::Output {
        self.save_failure(saved.er_save_into(title.into()))
    }
}

impl<T, E: ErSaveFailure<Mode>, Mode> ErResultSaveExt<Mode> for Result<T, E> {
    type Ok = T;
    type Output = E::Output;

    #[track_caller]
    fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> Result<T, E::Output> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.save_value(title, saved)),
        }
    }
}

#[cold]
#[inline(never)]
#[track_caller]
pub(crate) fn save_on<
    E: ErSaveFailure<Mode> + IntoErBranch<Input>,
    S: ErSaveRef + ?Sized,
    Mode,
    Input,
>(
    error: E,
    title: impl Into<String>,
    saved: impl FnOnce(&E::Error) -> &S,
) -> <E as ErSaveFailure<Mode>>::Output {
    let save = saved(error.er_error()).er_save_ref(title.into());
    error.save_failure(save)
}

impl<E: ErOwnedFailure> ErSaveFailure<ErSavedTree> for E {
    type Output = Self;

    fn save_failure(mut self, save: Option<ErSaved>) -> Self::Output {
        push_save(&mut self.tree_mut().sub, save);
        self
    }
}

impl<E: ErReportError<ErBoxedInput>> ErSaveFailure<ErBoxedInput> for E {
    type Output = ErTree<E>;

    fn save_failure(self, save: Option<ErSaved>) -> Self::Output {
        let mut tree = ErTree::from_top(self);
        push_save(&mut tree.sub, save);
        tree
    }
}

impl ErSaveFailure<ErReady> for ErBranch {
    type Output = Self;

    fn save_failure(mut self, save: Option<ErSaved>) -> Self {
        push_save(&mut self.sub, save);
        self
    }
}

impl<E: Error> ErSaveFailure<ErReady> for E {
    type Output = ErTree<E>;

    fn save_failure(self, save: Option<ErSaved>) -> Self::Output {
        let mut tree = ErTree::from_top(self);
        push_save(&mut tree.sub, save);
        tree
    }
}

impl<E: ErSavedPayload<Kind>, Kind> ErSaveFailure<(ErWithSaves, Kind)> for E {
    type Output = ErSavedResult<E>;

    fn save_failure(self, save: Option<ErSaved>) -> Self::Output {
        ErSavedResult {
            value: self,
            saved: save.into_iter().collect(),
        }
    }
}

impl<E> ErSaveFailure<ErWithSaves> for ErSavedResult<E> {
    type Output = Self;

    fn save_failure(mut self, save: Option<ErSaved>) -> Self {
        self.saved.extend(save);
        self
    }
}

/// A failed Result that already owns a tree. A Wrap with std_error also has the plain Error path.
#[doc(hidden)]
pub trait ErOwnedFailure: IntoErTree {
    fn tree_mut(&mut self) -> &mut ErTree<Self::Error>;
}

impl<E> ErOwnedFailure for ErTree<E> {
    fn tree_mut(&mut self) -> &mut ErTree<E> {
        self
    }
}
impl ErOwnedFailure for ErTestFailure {
    fn tree_mut(&mut self) -> &mut ErTree<Self::Error> {
        &mut self.tree
    }
}
impl<E: ErOwnedFailure> ErOwnedFailure for Box<E> {
    fn tree_mut(&mut self) -> &mut ErTree<Self::Error> {
        (**self).tree_mut()
    }
}

impl<P> ErSavedResult<P> {
    #[track_caller]
    pub fn into_tree<E>(self) -> ErTree<E>
    where
        P: ErSavedPayload<ErWithReport, Value = (E, Option<String>)>,
    {
        let (pair, saved) = self.into_saved_payload();
        report_pair_tree(pair, saved)
    }

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    #[track_caller]
    pub fn er_share<E>(self) -> ErSharedTree<E>
    where
        P: ErSavedPayload<ErWithReport, Value = (E, Option<String>)>,
    {
        self.into_tree().er_share()
    }
}
impl ErReportText for String {
    fn er_report_str(&self) -> Option<&str> {
        (!self.trim_start().is_empty()).then_some(self)
    }

    fn into_er_report_string(self) -> Option<String> {
        self.er_report_str().is_some().then_some(self)
    }
}
impl ErReportText for Option<String> {
    fn er_report_str(&self) -> Option<&str> {
        self.as_ref()?.er_report_str()
    }

    fn into_er_report_string(self) -> Option<String> {
        self?.into_er_report_string()
    }
}

/// Panics with the report as it is, a String's own Debug would quote it.
pub struct ReportText(pub String);
impl fmt::Debug for ReportText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A library's error with its report next to it, like `Result<T, (StartError, String)>`.
/// `.er()` puts the error in the tree and saves the report under the error's type, like `audio::StartError`.
/// An empty report, or a `None` one, saves nothing.
impl<E: Error + Into<ErBoxError> + 'static, R: ErReportText> IntoErBranch<ErWithReport> for (E, R) {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.0
    }

    #[track_caller]
    fn into_er_branch(self) -> ErBranch {
        branch_with_report(
            self.0.into_er_branch(),
            type_name::<E>(),
            self.1.into_er_report_string(),
        )
    }
}
impl<E: Error + Into<ErBoxError> + 'static, R: ErReportText> ErInputMut<ErWithReport> for (E, R) {
    fn er_input_error_mut(&mut self) -> &mut E {
        &mut self.0
    }
}
macro_rules! boxed_report {
    ($error:ty) => {
        impl<R: ErReportText> IntoErBranch<ErWithReport<$error>> for ($error, R) {
            type Error = $error;

            fn er_error(&self) -> &Self::Error {
                &self.0
            }

            #[track_caller]
            fn into_er_branch(self) -> ErBranch {
                branch_with_report(
                    self.0.into_er_branch(),
                    type_name::<$error>(),
                    self.1.into_er_report_string(),
                )
            }
        }
        impl<R: ErReportText> ErInputMut<ErWithReport<$error>> for ($error, R) {
            fn er_input_error_mut(&mut self) -> &mut Self::Error {
                &mut self.0
            }
        }
    };
}
boxed_report!(Box<dyn Error>);
boxed_report!(Box<dyn Error + Send + Sync>);
boxed_report!(Box<dyn Error + Send>);
boxed_report!(Box<dyn Error + Sync>);

fn branch_with_report(
    mut branch: ErBranch,
    title: &'static str,
    report: Option<String>,
) -> ErBranch {
    push_save(
        &mut branch.sub,
        report.map(|text| saved_report(title, text)),
    );
    branch
}
impl<E: IntoErBranch<Input>, Input> ErErrorExt<Input> for ErSavedResult<E> {}
/// So a library's `(Error, String)` prints and unwraps like an er result, `start().er_unwrap()`.
impl<E: ErReportError<Input>, R: ErReportText, Input> IntoErSnapshot<Input> for (E, R) {
    fn into_er_snapshot(self) -> ErSnapshot {
        pair_snapshot(
            self.0.as_error(),
            type_name::<E>(),
            self.1.into_er_report_string(),
        )
    }

    fn into_er_report_text(self) -> String {
        let (error, report) = self;
        pair_report(&error, report.into_er_report_string())
    }

    fn into_er_report_with_saved(self, saved: &[&[ErSaved]]) -> String {
        let (error, report) = self;
        pair_report_with_saved(error.as_error(), report.into_er_report_string(), saved)
    }
}

/// The same for a pair you keep around, `result.as_ref().er_report()`.
impl<E: ErReportError<Input>, R: ErReportText, Input> IntoErSnapshot<Input> for &(E, R) {
    fn into_er_snapshot(self) -> ErSnapshot {
        pair_snapshot(
            self.0.as_error(),
            type_name::<E>(),
            self.1.er_report_str().map(str::to_owned),
        )
    }

    fn into_er_report_text(self) -> String {
        match self.1.er_report_str() {
            Some(report) => report.to_owned(),
            None => report_string(self.0.as_error()),
        }
    }

    fn into_er_report_with_saved(self, saved: &[&[ErSaved]]) -> String {
        pair_report_with_saved(
            self.0.as_error(),
            self.1.er_report_str().map(str::to_owned),
            saved,
        )
    }
}

#[doc(hidden)]
pub trait ErSavedPayload<Kind> {
    type Value;

    fn into_saved_payload(self) -> (Self::Value, Vec<ErSaved>);
}
impl<E, R: ErReportText> ErSavedPayload<ErWithReport> for (E, R) {
    type Value = (E, Option<String>);

    fn into_saved_payload(self) -> (Self::Value, Vec<ErSaved>) {
        let (error, report) = self;
        ((error, report.into_er_report_string()), Vec::new())
    }
}
impl<P> ErSavedResult<P> {
    fn into_saved_payload<Kind>(self) -> (P::Value, Vec<ErSaved>)
    where
        P: ErSavedPayload<Kind>,
    {
        let (value, mut saved) = self.value.into_saved_payload();
        if saved.is_empty() {
            return (value, self.saved);
        }
        saved.extend(self.saved);

        (value, saved)
    }
}

impl<T, P, E> ErPresentationExt<ErWithReport> for Result<T, ErSavedResult<P>>
where
    P: ErSavedPayload<ErWithReport, Value = (E, Option<String>)>,
{
    type Ok = T;
    type Err = E;

    #[track_caller]
    fn er_tree(self) -> ErResult<T, E> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => {
                let (pair, saved) = error.into_saved_payload();
                Err(report_pair_tree(pair, saved))
            }
        }
    }

    fn er_report<Input>(self) -> Result<T, String>
    where
        E: ErReportError<Input>,
    {
        self.er_split_with(|(_, report)| report)
    }

    fn er_snapshot<Input>(self) -> Result<T, ErSnapshot>
    where
        E: ErReportError<Input>,
    {
        self.map_err(|error| {
            let ((error, report), saved) = error.into_saved_payload();
            let snapshot = pair_snapshot(error.as_error(), type_name::<E>(), report);
            snapshot_with_owned_saved(snapshot, saved)
        })
    }

    #[track_caller]
    fn er_split_with<A, Input>(self, into: impl FnOnce((E, String)) -> A) -> Result<T, A>
    where
        E: ErReportError<Input>,
    {
        self.map_err(|error| {
            let ((error, report), saved) = error.into_saved_payload();
            let report = pair_report_with_saved(error.as_error(), report, &[&saved]);
            into((error, report))
        })
    }
}
impl ErSaveFailure<ErSavedSnapshot> for ErSnapshot {
    type Output = Self;

    fn save_failure(mut self, save: Option<ErSaved>) -> Self {
        if let Some(saved) = save {
            self.push_save(TraceCache::default().capture_owned(saved));
        }
        self
    }
}
impl ErSaveFailure<ErSavedSnapshot> for Box<ErSnapshot> {
    type Output = ErSnapshot;

    fn save_failure(self, save: Option<ErSaved>) -> ErSnapshot {
        (*self).save_failure(save)
    }
}

macro_rules! saved_snapshot {
    ($($holder:ty),+) => {
        $(
            impl ErSavedPayload<ErSavedSnapshot> for $holder {
                type Value = Self;

                fn into_saved_payload(self) -> (Self, Vec<ErSaved>) {
                    (self, Vec::new())
                }
            }
        )+
    };
}
saved_snapshot!(&ErSnapshot, &mut ErSnapshot, Rc<ErSnapshot>);
#[cfg(target_has_atomic = "ptr")]
saved_snapshot!(Arc<ErSnapshot>);
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
saved_snapshot!(ErShared<ErSnapshot>);

impl<E, R: ErReportText> ErSavedPayload<ErSavedSnapshot> for &(E, R) {
    type Value = Self;

    fn into_saved_payload(self) -> (Self, Vec<ErSaved>) {
        (self, Vec::new())
    }
}

impl<P, Input> IntoErSnapshot<(ErSavedSnapshot, Input)> for ErSavedResult<P>
where
    P: ErSavedPayload<ErSavedSnapshot>,
    P::Value: IntoErSnapshot<Input>,
{
    fn into_er_snapshot(self) -> ErSnapshot {
        let (value, saved) = self.into_saved_payload();
        snapshot_with_owned_saved(value.into_er_snapshot(), saved)
    }

    fn into_er_report_text(self) -> String {
        let (value, saved) = self.into_saved_payload();
        value.into_er_report_with_saved(&[&saved])
    }

    fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
        let (value, saved) = self.into_saved_payload();
        with_prepended_slice(&saved, extra, |slices| {
            value.into_er_report_with_saved(slices)
        })
    }
}
impl<'a, E, Input> IntoErSnapshot<Input> for &'a ErSavedResult<E>
where
    &'a E: IntoErSnapshot<Input>,
{
    fn into_er_snapshot(self) -> ErSnapshot {
        snapshot_with_saved((&self.value).into_er_snapshot(), &self.saved)
    }

    fn into_er_report_text(self) -> String {
        (&self.value).into_er_report_with_saved(&[&self.saved])
    }

    fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
        with_prepended_slice(&self.saved, extra, |slices| {
            (&self.value).into_er_report_with_saved(slices)
        })
    }
}

impl<P, E, Input> IntoErSnapshot<(ErSavedTree, Input)> for ErSavedResult<P>
where
    P: ErSavedPayload<ErSavedTree>,
    P::Value: Deref<Target = ErTree<E>>,
    E: ErReportError<Input>,
{
    fn into_er_snapshot(self) -> ErSnapshot {
        let (tree, saved) = self.into_saved_payload();
        snapshot_with_owned_saved(tree.er_snapshot(), saved)
    }

    fn into_er_report_text(self) -> String {
        let (tree, saved) = self.into_saved_payload();
        report_with_saved(&tree, &[&saved])
    }

    fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
        let (tree, saved) = self.into_saved_payload();
        with_prepended_slice(&saved, extra, |slices| report_with_saved(&tree, slices))
    }
}
macro_rules! saved_tree_view {
    (with_payload $tree:ty) => {
        impl<E> ErSavedPayload<ErSavedTree> for $tree {
            type Value = Self;

            fn into_saved_payload(self) -> (Self, Vec<ErSaved>) {
                (self, Vec::new())
            }
        }

        saved_tree_view!($tree);
    };
    ($tree:ty) => {
        impl<E: ErReportError<Input>, Input> IntoErSnapshot<(ErSavedTree, Input)>
            for &ErSavedResult<$tree>
        {
            fn into_er_snapshot(self) -> ErSnapshot {
                snapshot_with_saved(self.value.er_snapshot(), &self.saved)
            }

            fn into_er_report_text(self) -> String {
                report_with_saved(&self.value, &[&self.saved])
            }

            fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
                with_prepended_slice(&self.saved, extra, |slices| {
                    report_with_saved(&self.value, slices)
                })
            }
        }
    };
}
saved_tree_view!(with_payload &ErTree<E>);
saved_tree_view!(with_payload &mut ErTree<E>);
saved_tree_view!(with_payload Rc<ErTree<E>>);
#[cfg(target_has_atomic = "ptr")]
saved_tree_view!(with_payload Arc<ErTree<E>>);
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
saved_tree_view!(with_payload ErSharedTree<E>);

// `stored.as_ref().er_save(..)` holds a borrowed pointer, which derefs to the pointer and not to the tree.
macro_rules! saved_tree_ref {
    ($holder:ty) => {
        impl<'a, E> ErSavedPayload<ErSavedTree> for &'a $holder {
            type Value = &'a ErTree<E>;

            fn into_saved_payload(self) -> (Self::Value, Vec<ErSaved>) {
                (&**self, Vec::new())
            }
        }

        saved_tree_view!(&$holder);
    };
}
saved_tree_ref!(Box<ErTree<E>>);
saved_tree_ref!(Rc<ErTree<E>>);
#[cfg(target_has_atomic = "ptr")]
saved_tree_ref!(Arc<ErTree<E>>);
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
saved_tree_ref!(ErSharedTree<E>);

fn with_prepended_slice<'a, R>(
    first: &'a [ErSaved],
    rest: &[&'a [ErSaved]],
    run: impl FnOnce(&[&'a [ErSaved]]) -> R,
) -> R {
    match rest {
        [] => run(&[first]),
        [second] => run(&[first, second]),
        _ => {
            let mut slices = Vec::with_capacity(rest.len() + 1);
            slices.push(first);
            slices.extend_from_slice(rest);
            run(&slices)
        }
    }
}

fn report_with_saved<E: ErReportError<Input>, Input>(
    tree: &ErTree<E>,
    extra: &[&[ErSaved]],
) -> String {
    let mut report = tree.internal_report();
    report.extra = extra;
    report.render_string()
}

fn snapshot_with_saved(mut snapshot: ErSnapshot, saved: &[ErSaved]) -> ErSnapshot {
    let mut traces = TraceCache::default();
    for item in saved {
        snapshot.push_save(traces.capture(item));
    }

    snapshot
}

fn snapshot_with_owned_saved(mut snapshot: ErSnapshot, saved: Vec<ErSaved>) -> ErSnapshot {
    let mut traces = TraceCache::default();
    for item in saved {
        snapshot.push_save(traces.capture_owned(item));
    }

    snapshot
}

fn pair_report<E: ErReportError<Input>, Input>(error: &E, report: Option<String>) -> String {
    report.unwrap_or_else(|| report_string(error.as_error()))
}

fn pair_report_with_saved(
    error: &(dyn Error + 'static),
    report: Option<String>,
    saved: &[&[ErSaved]],
) -> String {
    if let Some(report) = report {
        return append_saved_slices(report, saved);
    }

    InternalReport {
        top: error,
        sub: &[],
        extra: saved,
        src_location: None,
    }
    .render_string()
}

pub fn append_saved_slices(mut report: String, saved: &[&[ErSaved]]) -> String {
    if saved.iter().all(|slice| slice.is_empty()) {
        return report;
    }

    let end = report.trim_end_matches(['\n', '\r']).len();
    report.truncate(end);

    let failed = saved
        .iter()
        .try_for_each(|slice| write_saved_parts(&mut report, slice, &[]))
        .is_err();
    if failed {
        report.clear();
        report.push_str("ER_FMT_FAILED");
    } else if end == 0 {
        report.drain(..report.len() - report.trim_start_matches('\n').len());
    }

    report
}

fn saved_report(type_name: &'static str, report: String) -> ErSaved {
    ErSaved {
        title: without_generics(type_name).into(),
        kind: ErSavedKind::Text(report),
    }
}

/// You don't learn anything new from audio::StartError<audio::Branch<my_app::OpenErr, ..>>.
fn without_generics(name: &str) -> &str {
    // An error inside a method is `audio::Player<_>::start::StartErr` or `<audio::Player as Play>::start::StartErr`.
    if !name.ends_with('>') {
        return name;
    }

    let mut depth = 0;
    for (at, bracket) in name.rmatch_indices(['<', '>']) {
        // `Failure<'<'>`
        if name[..at].ends_with('\'') && name[at + 1..].starts_with('\'') {
            continue;
        }

        match bracket {
            "<" => depth -= 1,
            _ if name[..at].ends_with('-') => {}
            _ => depth += 1,
        }

        if depth == 0 {
            return &name[..at];
        }
    }

    name
}

fn pair_snapshot(
    error: &(dyn Error + 'static),
    title: &'static str,
    report: Option<String>,
) -> ErSnapshot {
    let mut sub = Vec::new();
    push_save(&mut sub, report.map(|text| saved_report(title, text)));

    ErSnapshot::capture(error, &sub, None)
}

#[track_caller]
fn report_pair_tree<E>((value, report): (E, Option<String>), extra: Vec<ErSaved>) -> ErTree<E> {
    let mut tree = ErTree::from_top(value);
    push_save(
        &mut tree.sub,
        report.map(|text| saved_report(type_name::<E>(), text)),
    );
    append_saves(&mut tree.sub, extra);
    tree
}

impl<E, R, Input> ErErrorExt<ErWithReport<Input>> for (E, R) where
    Self: IntoErBranch<ErWithReport<Input>>
{
}
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
impl<E: ErReportError<Input>, R: ErReportText, Input> ErShareReportExt<Input> for (E, R) {
    type Shared = ErSharedTree<E>;

    #[track_caller]
    fn er_share(self) -> Self::Shared {
        report_pair_tree((self.0, self.1.into_er_report_string()), Vec::new()).er_share()
    }
}
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
impl<T, E, R, Input> ErShareReportExt<Input> for Result<T, (E, R)>
where
    (E, R): ErShareReportExt<Input>,
{
    type Shared = Result<T, <(E, R) as ErShareReportExt<Input>>::Shared>;

    #[track_caller]
    fn er_share(self) -> Self::Shared {
        match self {
            Ok(value) => Ok(value),
            Err(pair) => Err(pair.er_share()),
        }
    }
}
impl<E: IntoErBranch<Input>, Input> IntoErBranch<Input> for ErSavedResult<E> {
    const UNLOCKS: bool = E::UNLOCKS;
    type Error = E::Error;

    fn er_error(&self) -> &E::Error {
        self.value.er_error()
    }

    #[track_caller]
    fn into_er_branch(self) -> ErBranch {
        let ErSavedResult { value, saved } = self;
        let mut branch = value.into_er_branch();
        saved::append_saves(&mut branch.sub, saved);
        branch
    }
}
impl<E: ErInputMut<Input>, Input> ErInputMut<Input> for ErSavedResult<E> {
    fn er_input_error_mut(&mut self) -> &mut E::Error {
        self.value.er_input_error_mut()
    }
}

impl<E: Error> ErSaveExt<ErReady> for E {
    type Output = ErTree<E>;

    #[track_caller]
    fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> ErTree<E> {
        ErTree::from_top(self).er_save(title, saved)
    }
}
impl<E: ErReportError<ErBoxedInput>> ErSaveExt<ErBoxedInput> for E {
    type Output = ErTree<E>;

    #[track_caller]
    fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> ErTree<E> {
        ErTree::from_top(self).er_save(title, saved)
    }
}

/// Print the saved reports after a report or snapshot that has none of its own.
pub fn write_saved_parts<W: fmt::Write + ?Sized>(
    writer: &mut W,
    saved: &[ErSaved],
    extra: &[ErSaved],
) -> fmt::Result {
    for saved in saved.iter().chain(extra) {
        write!(writer, "\n\n{saved}")?;
    }

    Ok(())
}

/// A file in er's own source, judged from where this file was compiled.
#[cfg(feature = "stack_traces")]
fn er_source(file: &str) -> bool {
    let here = file!().replace('\\', "/");
    let root = here.strip_suffix("impls/saved.rs").unwrap_or(&here);
    let root = root.trim_start_matches("./");
    let mut file = file.replace('\\', "/");

    // Backtrace prints files under the current dir as `./src/..`
    if file.starts_with("./")
        && let Ok(absolute) = path::absolute(&file)
    {
        file = absolute.to_string_lossy().replace('\\', "/");
    }

    if root == "src/" {
        let manifest = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
        return file
            .strip_prefix(&manifest)
            .is_some_and(|path| path.starts_with("/src/"));
    }

    !root.is_empty()
        && file
            .match_indices(root)
            .any(|(start, _)| start == 0 || file.as_bytes()[start - 1] == b'/')
}

#[cfg(feature = "stack_traces")]
fn trace_file(at: &str) -> Option<&str> {
    fn strip_number(path: &str) -> Option<&str> {
        let (prefix, suffix) = path.rsplit_once(':')?;
        (!suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())).then_some(prefix)
    }

    let path = strip_number(at.strip_prefix("at ")?)?;
    Some(strip_number(path).unwrap_or(path))
}

/// Short backtrace without er/capture frames or runtime frames below user code.
#[cfg(feature = "stack_traces")]
pub struct ShortTrace<'a>(pub &'a Backtrace);
#[cfg(feature = "stack_traces")]
impl fmt::Display for ShortTrace<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_short_trace(&self.0.to_string(), formatter)
    }
}

#[cfg(feature = "stack_traces")]
fn write_short_trace(text: &str, formatter: &mut impl fmt::Write) -> fmt::Result {
    struct Symbol<'a> {
        name: &'a str,
        at: Vec<&'a str>,
    }

    let mut symbols: Vec<Symbol<'_>> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let numbered = line.split_once(": ").filter(|(index, _)| {
            !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
        });

        if let Some((_, name)) = numbered {
            symbols.push(Symbol {
                name,
                at: Vec::new(),
            });
        } else if let Some(last) = symbols.last_mut()
            && line.starts_with("at ")
        {
            last.at.push(line);
        } else if !symbols.is_empty() && !line.is_empty() {
            symbols.push(Symbol {
                name: line,
                at: Vec::new(),
            });
        } else {
            return formatter.write_str(text);
        }
    }

    let runtime_start = symbols.iter().position(|symbol| {
        symbol.name.starts_with("std::") && symbol.name.contains("::__rust_begin_short_backtrace")
    });
    let mut keep = alloc::vec![true; symbols.len()];
    let mut caller_dropped = false;
    let mut below_app = true;
    for (index, symbol) in symbols.iter().enumerate().rev() {
        // Same cut as a panic's short backtrace. Thread starts and CRT frames below it don't look like std.
        if runtime_start.is_some_and(|start| start < index) {
            keep[index] = false;
            caller_dropped = true;
            continue;
        }

        let name = symbol.name;
        let mut files = symbol.at.iter().filter_map(|at| trace_file(at)).peekable();
        let resolved = files.peek().is_some();
        let application = files.any(|file| !not_yours(file) && !er_source(file));

        let app_trait_on_er = (name.starts_with("<er::") || name.starts_with("<er_unsync::"))
            && name.split_once(" as ").is_some_and(|(_, trait_part)| {
                !trait_part.starts_with("er::")
                    && !trait_part.starts_with("er_unsync::")
                    && !trait_part.starts_with("core::")
                    && !trait_part.starts_with("alloc::")
                    && !trait_part.starts_with("std::")
            });
        let er_frame = !app_trait_on_er
            && (name.starts_with("er::")
                || name.starts_with("<er::")
                || name.starts_with("er_unsync::")
                || name.starts_with("<er_unsync::")
                || name.contains(" as er::")
                || name.contains(" as er_unsync::")
                || name.starts_with("std::backtrace::Backtrace::"));
        let shim = name.starts_with("core::ops::function::")
            || name.starts_with('<') && name.contains(" as core::ops::function::");
        let runtime = name.starts_with("std::rt::")
            || name.starts_with("std::sys::")
            || name.starts_with("test::")
            || name.starts_with("__rust_")
            || matches!(
                name,
                "main" | "_start" | "__libc_start_main" | "start_thread" | "__clone"
            );

        let trim_tail = below_app && (resolved || runtime || shim);
        keep[index] = application || !(er_frame || shim && caller_dropped || trim_tail);
        if keep[index] {
            below_app = false;
        }
        caller_dropped = !keep[index];
    }

    if !keep.contains(&true) {
        return formatter.write_str(text);
    }

    let kept = symbols.iter().zip(&keep).filter(|(_, keep)| **keep);
    for (index, (symbol, _)) in kept.enumerate() {
        if index > 0 {
            formatter.write_str("\n")?;
        }

        write!(formatter, "{index:4}: {}", symbol.name)?;
        for at in &symbol.at {
            write!(formatter, "\n             {at}")?;
        }
    }
    Ok(())
}

#[cfg(all(test, feature = "stack_traces"))]
mod trace_tests {
    use super::{String, Vec, er_source, trace_file, write_short_trace};

    #[test]
    fn windows_paths() {
        assert_eq!(
            trace_file(r"at C:\repo\src\main.rs:42"),
            Some(r"C:\repo\src\main.rs")
        );
        assert_eq!(trace_file(r"at .\src\main.rs:42"), Some(r".\src\main.rs"));
    }

    #[test]
    fn app_frames() {
        assert!(!er_source("server/src/main.rs"));

        let trace = "0: <er::types::ErTree<E> as myapp::Trait>::capture\n    at server/src/main.rs:42\n1: myapp::unresolved\n2: std::rt::lang_start";
        let mut short = String::new();
        write_short_trace(trace, &mut short).unwrap();

        let names: Vec<_> = short
            .lines()
            .filter_map(|line| line.split_once(": ").map(|(_, name)| name))
            .collect();
        assert_eq!(
            names,
            [
                "<er::types::ErTree<E> as myapp::Trait>::capture",
                "myapp::unresolved"
            ]
        );
    }
}

// Saving each retry on the next one grows forever, so the older report becomes text.
const SNAPSHOT_LEVELS: usize = 8;

fn limit_snapshot_in_place(snapshot: &mut ErSnapshot, levels: usize) {
    for row in &mut snapshot.rows {
        let ErSnapshotRow::Saved { saved, .. } = row else {
            continue;
        };
        let ErSavedKind::Snapshot(inner) = &mut saved.kind else {
            continue;
        };

        if levels == 0 {
            saved.kind = ErSavedKind::Text(inner.er_report());
        } else {
            limit_snapshot_in_place(inner, levels - 1);
        }
    }
}
