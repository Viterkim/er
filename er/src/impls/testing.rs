#[cfg(feature = "macros")]
use crate::ErBoxedInput;
use crate::ErSub;
use crate::aggregate::ErAggregateItems;
use crate::internal::caller_location;
use crate::{
    ErAllItem, ErBranch, ErFields, ErFlat, ErFromFields, ErInput, ErSaveInput, ErTest, ErTestError,
    ErTestExt, ErTestFailure, ErTestInput, ErTestOptionNone, ErTestSource, ErTestUnexpectedOk,
    ErTestUnit, ErTestWrongErr, ErTree, IntoErBranch, IntoErTree,
};
#[cfg(feature = "macros")]
use crate::{
    ErAssertInput, ErBail, ErBailBranches, ErBailFields, ErBailRoot, ErBailTestTop, ErBailTree,
    ErNew, ErReady, ErWithReport,
};
use alloc::string::String;
#[cfg(feature = "macros")]
use core::marker::PhantomData;
use core::{
    error::Error,
    fmt, mem,
    ops::{Deref, DerefMut},
};

#[track_caller]
fn test_root<P: ErInput<Input>, Input>(input: P) -> ErBranch {
    let mut branch = input.into_er_input();
    if P::PLAIN && branch.error.is::<ErTestError>() {
        branch.src_location = caller_location();
    }

    branch
}

#[cfg(feature = "macros")]
impl<P: ErInput<Mode>, Mode> ErBailTestTop<(ErReady, Mode)> for P {
    #[track_caller]
    fn into_test_branch(self) -> ErBranch {
        test_root(self)
    }
}
#[cfg(feature = "macros")]
impl ErBailTestTop<ErTestUnit> for () {
    #[track_caller]
    fn into_test_branch(self) -> ErBranch {
        ErTree::from(ErTestError).into_er_branch()
    }
}
#[cfg(feature = "macros")]
impl<F: FnOnce(()) -> P, P: ErBailTestTop<Mode>, Mode> ErBailTestTop<(ErFields, Mode)> for F {
    #[track_caller]
    fn into_test_branch(self) -> ErBranch {
        self(()).into_test_branch()
    }
}
#[cfg(feature = "macros")]
impl<P: ErBailTestTop<Mode>, Kind, Mode> ErBailBranches<ErBailRoot<P, Kind>, ErTestFailure, Mode>
    for i32
{
    type Top = ErBranch;

    #[track_caller]
    fn prepare(self, root: ErBailRoot<P, Kind>) -> (PhantomData<ErTestFailure>, ErTree<ErBranch>) {
        let mut branch = root.0.into_test_branch();
        if branch.error.is_shared() {
            branch = ErTree::new(ErTestError, [branch]).into_er_branch();
        }

        let tree = ErTree {
            sub: mem::take(&mut branch.sub).into(),
            ..ErTree::from_top(branch)
        };
        (PhantomData, tree)
    }
}
#[cfg(feature = "macros")]
impl ErBailTree<ErTestFailure> for ErTree<ErBranch> {
    #[track_caller]
    fn finish(self, _: PhantomData<ErTestFailure>) -> ErTestFailure {
        let mut branch = self.top;
        branch.sub = self.sub.into();
        ErTestFailure::from_branch(branch)
    }
}

#[cfg(feature = "macros")]
#[track_caller]
pub fn expect_error<E>(result: impl crate::ErValueExt<Err = E>) -> ErTest<E> {
    match result.er_value_input() {
        Err(error) => Ok(error),
        Ok(_) => Err(ErTestFailure::from(ErTestUnexpectedOk)),
    }
}

impl ErTestFailure {
    #[cfg_attr(feature = "src_locations", track_caller)]
    pub fn new<Input>(error: impl ErInput<Input>) -> Self {
        Self::from_branch(test_root(error))
    }

    #[inline(never)]
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn from_branch(mut branch: ErBranch) -> Self {
        // Keep a test helper's own ErTestError layer if it came from a different line.
        let here = caller_location();
        let same_line = match (branch.src_location, here) {
            (Some(there), Some(here)) => there.file() == here.file() && there.line() == here.line(),
            (None, _) | (_, None) => true,
        };
        let tree = if !branch.error.is_shared() && branch.error.is::<ErTestError>() && same_line {
            ErTree {
                top: ErTestError,
                sub: mem::take(&mut branch.sub).into(),
                src_location: branch.src_location.or(here),
            }
        } else {
            ErTree {
                top: ErTestError,
                sub: alloc::vec![ErSub::Branch(branch)].into(),
                src_location: here,
            }
        };

        Self { tree }
    }

    #[doc(hidden)]
    #[cfg_attr(feature = "src_locations", track_caller)]
    pub fn __er_expected<Input>(error: impl ErInput<Input>, expected: &'static str) -> Self {
        Self::new(ErTree::new(ErTestWrongErr { expected }, [error]))
    }
}
#[diagnostic::do_not_recommend]
impl<E: IntoErBranch> ErTestSource for E {}
impl<E: ErTestSource> From<E> for ErTestFailure {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn from(error: E) -> Self {
        Self::new(error)
    }
}
impl fmt::Display for ErTestFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.tree.internal_report(), formatter)
    }
}
impl fmt::Debug for ErTestFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl Deref for ErTestFailure {
    type Target = ErTree<ErTestError>;

    fn deref(&self) -> &Self::Target {
        &self.tree
    }
}
impl DerefMut for ErTestFailure {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tree
    }
}
impl ErTestFailure {
    /// Save another report on the test failure.
    pub fn er_save(mut self, title: impl Into<String>, saved: impl ErSaveInput) -> Self {
        self.tree = self.tree.er_save(title, saved);
        self
    }

    /// Add errors below the test failure.
    #[track_caller]
    pub fn er_add<Mode, Kind>(
        mut self,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> Self {
        self.tree = self.tree.er_add(items);
        self
    }
}
impl IntoErTree for ErTestFailure {
    type Error = ErTestError;

    fn into_er_tree(self) -> ErTree<ErTestError> {
        self.tree
    }
}
#[diagnostic::do_not_recommend]
impl ErInput for ErTestFailure {
    type Error = ErTestError;

    fn er_input_error(&self) -> &ErTestError {
        &self.tree.top
    }

    fn into_er_input(self) -> ErBranch {
        self.tree.into_er_branch()
    }
}
impl fmt::Display for ErTestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TestError")
    }
}
impl fmt::Debug for ErTestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErTestError {}
impl ErFromFields<(), ErFields> for ErTestError {
    fn er_from_fields((): ()) -> Self {
        Self
    }
}

impl fmt::Display for ErTestOptionNone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Option was None")
    }
}
impl fmt::Debug for ErTestOptionNone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErTestOptionNone {}

impl fmt::Display for ErTestUnexpectedOk {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Expected an error, but it was Ok")
    }
}
impl fmt::Debug for ErTestUnexpectedOk {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErTestUnexpectedOk {}

impl fmt::Display for ErTestWrongErr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Expected {}, but got the error below",
            self.expected
        )
    }
}
impl fmt::Debug for ErTestWrongErr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErTestWrongErr {}

impl<T> ErTestExt for Option<T> {
    type Ok = T;
    type Err = ErTestOptionNone;

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_test(self) -> ErTest<T> {
        match self {
            Some(value) => Ok(value),
            None => Err(ErTestFailure::from(ErTestOptionNone)),
        }
    }
}
impl<T> ErTestExt for ErFlat<T> {
    type Ok = T;
    type Err = ErTestOptionNone;

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_test(self) -> ErTest<T> {
        match self.result {
            Ok(value) => Ok(value),
            Err(Some(branch)) => Err(ErTestFailure::new(branch)),
            Err(None) => Err(ErTestFailure::from(ErTestOptionNone)),
        }
    }
}
#[diagnostic::do_not_recommend]
impl<E: ErInput<Input>, Input> ErTestInput<Input> for E {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_test_failure(self) -> ErTestFailure {
        ErTestFailure::new(self)
    }
}
#[diagnostic::do_not_recommend]
impl ErTestInput<ErTestUnit> for () {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_test_failure(self) -> ErTestFailure {
        ErTestFailure {
            tree: ErTree::from(ErTestError),
        }
    }
}

impl<T, E, Input> ErTestExt<Input> for Result<T, E> {
    type Ok = T;
    type Err = E;

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_test(self) -> ErTest<T>
    where
        E: ErTestInput<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_test_failure()),
        }
    }
}

#[cfg(feature = "macros")]
impl<F: FnOnce(()) -> E, E: ErInput<Input>, Input> ErBail<ErTestFailure, (ErFields, Input)> for F {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail(self) -> ErTestFailure {
        ErTestFailure::new(self(()))
    }
}
#[cfg(feature = "macros")]
impl<E: ErInput<Input>, Input> ErBailFields<ErTestFailure, (ErFields, Input)> for E {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail_fields(self) -> ErTestFailure {
        ErTestFailure::new(self)
    }
}

#[cfg(feature = "macros")]
impl<E: ErInput<ErWithReport<Input>>, Input> ErBail<ErTestFailure, ErWithReport<Input>> for E {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail(self) -> ErTestFailure {
        ErTestFailure::new(self)
    }
}
#[cfg(feature = "macros")]
impl<F: FnOnce() -> E, E: ErInput<ErWithReport<Input>>, Input>
    ErBail<ErTestFailure, (ErWithReport<Input>,)> for F
{
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail(self) -> ErTestFailure {
        ErTestFailure::new(self())
    }
}

#[cfg(feature = "macros")]
impl<E: ErInput<ErBoxedInput>> ErBail<ErTestFailure, ErBoxedInput> for E {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail(self) -> ErTestFailure {
        ErTestFailure::new(self)
    }
}
#[cfg(feature = "macros")]
impl<F: FnOnce() -> E, E: ErInput<ErBoxedInput>> ErBail<ErTestFailure, (ErBoxedInput,)> for F {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn er_bail(self) -> ErTestFailure {
        ErTestFailure::new(self())
    }
}

#[cfg(feature = "macros")]
#[diagnostic::do_not_recommend]
impl<E: ErInput<Input, Error = Top>, Input, Top: ?Sized> ErAssertInput<i32, Input, Top> for E {
    fn top(&self, _: i32, _: PhantomData<Top>) -> &Top {
        self.er_input_error()
    }

    #[track_caller]
    fn wrong(self, _: i32, expected: &'static str) -> ErTestFailure {
        ErTestFailure::__er_expected(self, expected)
    }
}

#[cfg(feature = "macros")]
impl<E> ErNew<ErTree<E>> {
    // Without this the 85 in `err if err.code == 85` is just an `{integer}`.
    pub fn __er_assert_top(&self) -> PhantomData<E> {
        PhantomData
    }
}

#[cfg(feature = "macros")]
#[diagnostic::do_not_recommend]
impl<E: Error + 'static> ErAssertInput<u8, (), E> for ErTree<E> {
    fn top(&self, _: u8, _: PhantomData<E>) -> &E {
        &self.top
    }

    #[track_caller]
    fn wrong(self, _: u8, expected: &'static str) -> ErTestFailure {
        ErTestFailure::__er_expected(self.er_report(), expected)
    }
}
