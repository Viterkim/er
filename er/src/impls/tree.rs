use crate::ErSrcLocation;
use crate::aggregate::{self, ErAggregateItems};
#[cfg(not(er_unsync))]
use crate::impls::boxed::freeze;
use crate::impls::branch::{find_below, find_here};
use crate::impls::saved;
use crate::internal::caller_location;
use crate::lines;
use crate::{
    ErAllItem, ErBoxError, ErBoxedInput, ErBoxedTreeExt, ErBranch, ErFindAll, ErInput, ErInputMut,
    ErIntoError, ErLineError, ErReportError, ErSaveInput, ErSnapshot, ErSources, ErTree,
    ErTreeContext, ErTreeInput, ErTreeSource, ErWalkTree, ErWithFields, ErWithMutFields,
    InternalReport, IntoErBranch, IntoErTree, IntoErTreeRef,
};
use crate::{ErLevel, ErSub, ErValue};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{convert::identity, error::Error, fmt, ops::Deref, slice};

impl<E: Error + 'static> ErTree<E> {
    /// Create a tree with this error on top and any sub errors below it.
    #[track_caller]
    pub fn new<Mode, Kind>(
        error: E,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> Self {
        // Declare sub before top so a panic in append drops top before the partial vec.
        let mut sub = Vec::new();
        let top = error;
        aggregate::append(&mut sub, items);
        Self {
            top,
            src_location: caller_location(),
            sub,
        }
    }

    /// Erase the top, keeping its sub errors and saved reports.
    pub fn into_er_branch(self) -> ErBranch
    where
        E: Into<ErBoxError>,
    {
        IntoErBranch::into_er_branch(self)
    }

    /// Returns the FIRST match.
    ///
    /// `error.er_find::<io::Error>()`
    pub fn er_find<T: Error + 'static>(&self) -> Option<&T> {
        self.internal_report().find()
    }

    /// True if this type is anywhere in the tree or its native sources.
    pub fn er_contains<T: Error + 'static>(&self) -> bool {
        self.er_find::<T>().is_some()
    }

    /// Finds all the instances of an error type, for when you have duplicates.
    ///
    /// `error.er_find_all::<PortErr>().find(|err| err.input == "aint_even_a_number_cmon_man")`
    pub fn er_find_all<T: Error + 'static>(&self) -> ErFindAll<'_, T> {
        ErFindAll::new(&self.top, &self.sub)
    }
}
impl<E: ErReportError<ErBoxedInput>> ErBoxedTreeExt for ErTree<E> {
    fn er_find<T: Error + 'static>(&self) -> Option<&T> {
        self.internal_report().find()
    }

    fn er_find_all<T: Error + 'static>(&self) -> ErFindAll<'_, T> {
        ErFindAll::new(self.top.as_error(), &self.sub)
    }
}

impl<'a> InternalReport<'a> {
    pub fn find<T: Error + 'static>(&self) -> Option<&'a T> {
        find_here(self.top).or_else(|| find_below(ErLevel::new(self.sub)))
    }
}
impl<E, A, P, Form, Input> ErTreeContext<E, A, (Form, Input)> for P
where
    ErTree<E>: IntoErBranch<Input>,
    P: ErIntoError<A, Form>,
    A: Error + 'static,
{
    #[inline]
    #[track_caller]
    fn with_top(self, tree: ErTree<E>) -> ErTree<A> {
        with_source(self.er_into_error(), tree)
    }
}
impl<E> ErTree<E> {
    /// Build the new top from fields taken from the old top.
    ///
    /// `let error = error.er_with(|err| err.code);`
    #[track_caller]
    pub fn er_with<A>(
        self,
        fields: impl ErWithFields<E, Fields: ErTreeContext<E, A, impl Sized>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        fields(&self.top).with_top(self)
    }

    /// Like `.er_with()`, but borrows `&mut E` so you can `.take()` fields out of the old top.
    #[track_caller]
    pub fn er_with_mut<A>(
        mut self,
        fields: impl ErWithMutFields<E, Fields: ErTreeContext<E, A, impl Sized>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        fields(&mut self.top).with_top(self)
    }

    /// Like `.er_with()`, but you get the whole tree in the closure.
    #[track_caller]
    pub fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<Self, Fields: ErTreeContext<E, A, impl Sized>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        fields(&self).with_top(self)
    }

    #[inline]
    fn into_branch(self, box_top: impl FnOnce(E) -> ErBoxError) -> ErBranch {
        ErBranch {
            error: ErValue::new(box_top(self.top)),
            sub: self.sub,
            src_location: self.src_location,
        }
    }

    /// Start a tree from any top error, including boxed errors like `ErBoxError`.
    #[inline]
    #[track_caller]
    pub fn from_top(top: E) -> Self {
        Self {
            top,
            sub: Vec::new(),
            src_location: caller_location(),
        }
    }

    /// The report a line at a time, without line endings. Only formats once.
    pub fn for_each_line<Input>(&self, emit: impl FnMut(&str)) -> fmt::Result
    where
        E: ErReportError<Input>,
    {
        lines::for_each_line(&self.internal_report(), emit)
    }

    /// Like `for_each_line()`, but the callback can fail.
    pub fn try_for_each_line<X, Input>(
        &self,
        emit: impl FnMut(&str) -> Result<(), X>,
    ) -> Result<(), ErLineError<X>>
    where
        E: ErReportError<Input>,
    {
        lines::try_for_each_line(&self.internal_report(), emit)
    }

    /// Direct sub errors and saved reports on this tree, in the order they were added.
    #[inline]
    pub fn er_sub(&self) -> slice::Iter<'_, ErSub> {
        self.sub.iter()
    }

    /// Walk this tree in report order, including native sources and saved reports.
    pub fn er_walk_tree<Input>(&self) -> ErWalkTree<'_>
    where
        E: ErReportError<Input>,
    {
        let report = self.internal_report();
        ErWalkTree::new(report.top, report.sub, report.src_location)
    }

    /// Follows the root's `source()` chain.
    #[inline]
    pub fn er_sources<Input>(&self) -> ErSources<'_>
    where
        E: ErReportError<Input>,
    {
        ErSources::from_root(self.top.as_error())
    }

    /// Save the messages, tree structure and locations, without keeping the errors.
    pub fn er_snapshot<Input>(&self) -> ErSnapshot
    where
        E: ErReportError<Input>,
    {
        let report = self.internal_report();
        ErSnapshot::capture(report.top, report.sub, report.src_location)
    }

    pub(crate) fn internal_report<Input>(&self) -> InternalReport<'_>
    where
        E: ErReportError<Input>,
    {
        InternalReport::new(self)
    }

    /// The whole report as text, borrows the tree.
    #[must_use]
    pub fn er_report<Input>(&self) -> String
    where
        E: ErReportError<Input>,
    {
        InternalReport::render_tree(self.top.as_error(), &self.sub, self.src_location)
    }

    /// Write the report straight to a buffer. The writer can return `fmt::Error` to stop early.
    pub fn er_write_report<Input>(&self, mut writer: &mut (impl fmt::Write + ?Sized)) -> fmt::Result
    where
        E: ErReportError<Input>,
    {
        self.internal_report().write_to(&mut writer)
    }

    /// Save another report on this tree.
    pub fn er_save(mut self, title: impl Into<String>, saved: impl ErSaveInput) -> Self {
        saved::push_save(&mut self.sub, saved.er_save_into(title.into()));
        self
    }

    /// Add an error, tree or Result below the current top. Successful Results are skipped.
    /// An existing tree keeps its location. A plain error gets the line where you call `.er_add()`.
    /// Pass a collection or iterator to add several. Use `er_add!(tree, [first, second])` for different types.
    #[track_caller]
    #[inline]
    pub fn er_add<Mode, Kind>(
        mut self,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> Self {
        aggregate::append(&mut self.sub, items);
        self
    }

    /// Use another line than where you called `.er()`, like your caller's in async code.
    pub fn er_at(mut self, location: ErSrcLocation) -> Self {
        // A plain error below has the same line, and it only stays hidden when both are equal.
        for sub in &mut self.sub {
            if let ErSub::Branch(branch) = sub
                && self.src_location.is_some()
                && branch.src_location == self.src_location
                && branch.sub.iter().all(|sub| matches!(sub, ErSub::Saved(_)))
                && !branch.error.is_shared()
            {
                branch.src_location = Some(location);
            }
        }

        self.src_location = Some(location);
        self
    }

    /// Take the top error and its whole report out of the tree.
    #[must_use]
    #[track_caller]
    pub fn er_split<Input>(self) -> (E, String)
    where
        E: ErReportError<Input>,
    {
        self.er_split_with(identity)
    }

    /// Give the top error and its report to the closure.
    #[track_caller]
    pub fn er_split_with<A, Input>(self, into: impl FnOnce((E, String)) -> A) -> A
    where
        E: ErReportError<Input>,
    {
        let report = self.er_report();
        let Self { top, sub, .. } = self;

        // Kept in a local while the rest drops, a panicking destructor below would leak it otherwise.
        let output = into((top, report));
        drop(sub);

        output
    }
}
/// `?` turns a tree into the pair for you, so a function returning `Result<T, (MyErr, String)>` can use `.er(..)?`
/// like normal, no `.er_split()` needed.
impl<E: Error + 'static> From<ErTree<E>> for (E, String) {
    fn from(tree: ErTree<E>) -> Self {
        tree.er_split_with(|pair| pair)
    }
}
impl<E> IntoErTree for ErTree<E> {
    type Error = E;

    fn into_er_tree(self) -> Self {
        self
    }
}
impl<'a, E> IntoErTreeRef<'a> for &'a ErTree<E> {
    type Error = E;

    fn into_er_tree_ref(self) -> &'a ErTree<Self::Error> {
        self
    }
}
impl<'a, 'b, P: Deref + ?Sized> IntoErTreeRef<'a> for &'b P
where
    &'b P::Target: IntoErTreeRef<'a>,
{
    type Error = <&'b P::Target as IntoErTreeRef<'a>>::Error;

    fn into_er_tree_ref(self) -> &'a ErTree<Self::Error> {
        <&'b P::Target as IntoErTreeRef<'a>>::into_er_tree_ref(self)
    }
}
impl<'a, 'b, P: ?Sized> IntoErTreeRef<'a> for &'b mut P
where
    &'b P: IntoErTreeRef<'a>,
{
    type Error = <&'b P as IntoErTreeRef<'a>>::Error;

    fn into_er_tree_ref(self) -> &'a ErTree<Self::Error> {
        <&'b P as IntoErTreeRef<'a>>::into_er_tree_ref(self)
    }
}
impl<E, X: ErTreeInput<E>> From<X> for ErTree<E> {
    #[track_caller]
    fn from(error: X) -> Self {
        error.into_tree_input()
    }
}
impl<E: Error + 'static> ErTreeSource for E {}
impl<E: Error + 'static> ErTreeInput<E> for E {
    #[track_caller]
    fn into_tree_input(self) -> ErTree<E> {
        ErTree::from_top(self)
    }
}
impl<E: Into<ErBoxError>> IntoErBranch for ErTree<E> {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.top
    }

    #[inline]
    fn into_er_branch(self) -> ErBranch {
        self.into_branch(Into::into)
    }
}
impl<E: Into<ErBoxError>> ErInputMut for ErTree<E> {
    fn er_input_error_mut(&mut self) -> &mut E {
        &mut self.top
    }
}

macro_rules! boxed_top {
    ($top:ty) => {
        impl IntoErBranch<ErBoxedInput> for ErTree<$top> {
            type Error = $top;

            fn er_error(&self) -> &Self::Error {
                &self.top
            }

            #[inline]
            fn into_er_branch(self) -> ErBranch {
                #[cfg(er_unsync)]
                return self.into_branch(|top| top);
                #[cfg(not(er_unsync))]
                self.into_branch(|top| freeze(&*top))
            }
        }
        impl ErInputMut<ErBoxedInput> for ErTree<$top> {
            fn er_input_error_mut(&mut self) -> &mut Self::Error {
                &mut self.top
            }
        }
    };
}
#[cfg(not(er_unsync))]
boxed_top!(Box<dyn Error>);
#[cfg(er_unsync)]
boxed_top!(Box<dyn Error + Send + Sync>);
boxed_top!(Box<dyn Error + Send>);
boxed_top!(Box<dyn Error + Sync>);

#[inline]
#[track_caller]
pub fn with_source<E, Input>(top: E, source: impl ErInput<Input>) -> ErTree<E>
where
    E: Error + 'static,
{
    build_tree(top, source)
}

/// The body of `with_source`, for a cold function that builds the error too and shouldn't pay for a second call.
#[inline(always)]
#[track_caller]
pub fn build_tree<E, Input>(top: E, source: impl ErInput<Input>) -> ErTree<E>
where
    E: Error + 'static,
{
    ErTree {
        top,
        src_location: caller_location(),
        sub: boxed_sub(source).into_vec(),
    }
}

// Weird on purpose, `Box::new([branch])` and a Vec are both slower here.
// `inline(never)` is slower too, it copies the tree first.
#[cold]
#[inline]
#[track_caller]
fn boxed_sub<Input>(source: impl ErInput<Input>) -> Box<[ErSub]> {
    let list = Box::<[ErSub; 1]>::new_uninit();
    Box::write(list, [ErSub::Branch(source.into_er_input())]) as Box<[ErSub]>
}
