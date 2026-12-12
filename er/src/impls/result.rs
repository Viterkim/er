#[cfg(er_unsync)]
use crate::ErBoxedInput;
use crate::impls::tree::{build_tree, with_source};
use crate::internal::{ErInputMut, ErWithFields, ErWithMutFields, caller_location, er_make_cold};
use crate::{
    ErAllItem, ErAllOption, ErAllResult, ErBranch, ErFlat, ErFlatExt, ErLineError, ErLineInput,
    ErOptionInput,
};
#[cfg(feature = "macros")]
use crate::{
    ErBail, ErBailFields, ErBailTarget, ErBuildFrom, ErFieldInput, ErFieldsFor, ErForm,
    ErFromFields, ErReady, ErValueForm,
};
use crate::{
    ErBorrowedPresentationExt, ErBoxError, ErContextExt, ErErrorContextExt, ErErrorExt, ErInput,
    ErMake, ErPollExt, ErPresentationExt, ErReportError, ErResult, ErResultExt, ErSnapshot,
    ErSnapshotPresentationExt, ErSub, ErTree, ErValueExt, IntoErSnapshot, IntoErTree,
    IntoErTreeRef,
};
#[cfg(er_unsync)]
use alloc::boxed::Box;
use alloc::string::String;

use core::error::Error;
#[cfg(feature = "macros")]
use core::fmt;
use core::task::Poll;

impl<T: ErInput<Input>, Mode, Input> ErErrorContextExt<Mode, Input> for T {}
impl<T: Into<ErBoxError>> ErErrorExt for T {}
impl ErErrorExt for ErBranch {}

#[cfg(er_unsync)]
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Send + Sync> {}
#[cfg(er_unsync)]
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Send> {}
#[cfg(er_unsync)]
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Sync> {}

impl<T, E: ErInput<Input>, Mode, Input> ErContextExt<Mode, Input> for Result<T, E> {
    type Ok = T;

    // Needs the hint, LLVM doesn't always inline it and the Ok path pays.
    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self {
            Ok(value) => Ok(value),
            // Only cheap stuff here, the rest goes cold so `.er()` stays fast. Lock errors go cold too, their guard
            // has to drop before your closure runs.
            Err(source) if !er_make_cold(&error) && !<E as ErInput<Input>>::UNLOCKS => {
                Err(with_source(error.er_make(), source))
            }
            // Hand over the whole Result, moving the tree out first is slower.
            Err(_) => context_result(error, self),
        }
    }
}

#[cold]
#[inline(never)]
#[track_caller]
fn context_result<T, E: ErInput<Input>, A: Error + 'static, Mode, Input>(
    error: impl ErMake<A, Mode>,
    result: Result<T, E>,
) -> ErResult<T, A> {
    match result {
        Ok(value) => Ok(value),
        Err(source) => {
            let branch = source.into_er_input();
            let top = error.er_make();

            // `build_tree` is slower for `ErTree`.
            if E::PLAIN {
                Err(build_tree(top, branch))
            } else {
                Err(ErTree {
                    top,
                    src_location: caller_location(),
                    sub: alloc::vec![ErSub::Branch(branch)],
                })
            }
        }
    }
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context<A, Mode, Input>(
    error: impl ErMake<A, Mode>,
    source: impl ErInput<Input>,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let branch = source.into_er_input();
    build_tree(error.er_make(), branch)
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context_with<A, Mode, Input, E: ErInput<Input>>(
    fields: impl ErWithFields<E::Error, A, Mode>,
    source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields.er_with_fields(source.er_input_error());
    build_tree(error, source)
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context_with_mut<A, Mode, Input, E: ErInputMut<Input>>(
    fields: impl ErWithMutFields<E::Error, A, Mode>,
    mut source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields.er_with_mut_fields(source.er_input_error_mut());
    build_tree(error, source)
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context_with_tree<A, Mode, Input, E: ErInput<Input>>(
    fields: impl ErWithFields<E, A, Mode>,
    source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields.er_with_fields(&source);
    build_tree(error, source)
}

#[cold]
#[inline(never)]
#[track_caller]
fn missing<A, Mode>(error: impl ErMake<A, Mode>) -> ErTree<A>
where
    A: Error + 'static,
{
    ErTree::from_top(error.er_make())
}

impl<T, E: ErInput<Input>, Mode, Input> ErPollExt<Mode, Input> for Poll<Result<T, E>> {
    type Ready<A> = ErResult<T, A>;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> Poll<ErResult<T, A>>
    where
        A: Error + 'static,
    {
        match self {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Ok(value)) => Poll::Ready(Ok(value)),
            Poll::Ready(err @ Err(_)) => Poll::Ready(err.er(error)),
        }
    }
}
impl<T, E: ErInput<Input>, Mode, Input> ErPollExt<Mode, Input> for Poll<Option<Result<T, E>>> {
    type Ready<A> = Option<ErResult<T, A>>;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> Poll<Option<ErResult<T, A>>>
    where
        A: Error + 'static,
    {
        match self {
            Poll::Pending => Poll::Pending,
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Ready(Some(Ok(value))) => Poll::Ready(Some(Ok(value))),
            Poll::Ready(Some(err @ Err(_))) => Poll::Ready(Some(err.er(error))),
        }
    }
}

impl<T, E, Input> ErResultExt<Input> for Result<T, E> {
    type Ok = T;
    type Err = E;

    fn er_result_input(self) -> Result<T, E> {
        self
    }
}
impl<T, E> ErValueExt for Result<T, E> {
    type Ok = T;
    type Err = E;

    fn er_value_input(self) -> Result<T, E> {
        self
    }
}
impl<T, E: IntoErTree> ErPresentationExt for Result<T, E> {
    type Ok = T;
    type Err = E::Error;

    fn er_tree(self) -> ErResult<T, E::Error> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree()),
        }
    }

    // A match on purpose, a closure would cut off the caller's line for a type that builds its tree right here.
    #[track_caller]
    fn er_report<Input>(self) -> Result<T, String>
    where
        E::Error: ErReportError<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree().er_report()),
        }
    }

    #[track_caller]
    fn er_snapshot<Input>(self) -> Result<T, ErSnapshot>
    where
        E::Error: ErReportError<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree().er_snapshot()),
        }
    }
}

impl<T, E: IntoErSnapshot<Input>, Input> ErSnapshotPresentationExt<Input> for Result<T, E> {
    type Ok = T;

    fn er_report(self) -> Result<T, String> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_report_text()),
        }
    }

    fn er_snapshot(self) -> Result<T, ErSnapshot> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_snapshot()),
        }
    }
}

impl<'a, T, E: IntoErTreeRef<'a>> ErBorrowedPresentationExt<'a> for Result<T, E> {
    type Ok = T;
    type Err = E::Error;

    fn er_tree(self) -> Result<T, &'a ErTree<E::Error>> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree_ref()),
        }
    }

    fn er_report<Input>(self) -> Result<T, String>
    where
        E::Error: ErReportError<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree_ref().er_report()),
        }
    }

    fn er_snapshot<Input>(self) -> Result<T, ErSnapshot>
    where
        E::Error: ErReportError<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_tree_ref().er_snapshot()),
        }
    }
}

impl<T, Mode> ErContextExt<Mode> for Option<T> {
    type Ok = T;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self {
            Some(value) => Ok(value),
            None if !er_make_cold(&error) => Err(ErTree::from_top(error.er_make())),
            None => Err(missing(error)),
        }
    }
}

impl<T, E1: ErInput<I1>, E2: ErInput<I2>, I1, I2> ErFlatExt<(I1, I2)>
    for Result<Result<T, E1>, E2>
{
    type Flat = Result<T, ErBranch>;

    #[inline]
    #[track_caller]
    fn er_flat(self) -> Result<T, ErBranch> {
        match self {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(inner)) => Err(inner.into_er_input()),
            Err(outer) => Err(outer.into_er_input()),
        }
    }
}
impl<T, E: ErInput<Input>, Input> ErFlatExt<ErOptionInput<Input>> for Result<Option<T>, E> {
    type Flat = ErFlat<T>;

    #[inline]
    #[track_caller]
    fn er_flat(self) -> ErFlat<T> {
        let result = match self {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(None),
            Err(error) => Err(Some(error.into_er_input())),
        };
        ErFlat { result }
    }
}
impl<E: ErInput<Input>, Input> ErFlatExt<ErLineInput<Input>> for Result<(), ErLineError<E>> {
    type Flat = Result<(), ErBranch>;

    #[inline]
    #[track_caller]
    fn er_flat(self) -> Result<(), ErBranch> {
        match self {
            Ok(value) => Ok(value),
            Err(ErLineError::Format(error)) => Err(error.into_er_input()),
            Err(ErLineError::Callback(error)) => Err(error.into_er_input()),
        }
    }
}
impl<T, E: ErInput<Input>, Input> ErFlatExt<Input> for Option<Result<T, E>> {
    type Flat = ErFlat<T>;

    #[inline]
    #[track_caller]
    fn er_flat(self) -> ErFlat<T> {
        let result = match self {
            Some(Ok(value)) => Ok(value),
            None => Err(None),
            Some(Err(error)) => Err(Some(error.into_er_input())),
        };
        ErFlat { result }
    }
}
impl<T, E: ErInput<Input>, Input> ErFlatExt<Input> for ErFlat<Result<T, E>> {
    type Flat = ErFlat<T>;

    #[inline]
    #[track_caller]
    fn er_flat(self) -> ErFlat<T> {
        let result = match self.result {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(inner)) => Err(Some(inner.into_er_input())),
            Err(outer) => Err(outer),
        };
        ErFlat { result }
    }
}

impl<T> ErFlatExt for ErFlat<Option<T>> {
    type Flat = ErFlat<T>;

    #[inline]
    fn er_flat(self) -> ErFlat<T> {
        let result = match self.result {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(None),
            Err(outer) => Err(outer),
        };
        ErFlat { result }
    }
}

impl<T, Mode> ErContextExt<Mode> for ErFlat<T> {
    type Ok = T;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self.result {
            Ok(value) => Ok(value),
            Err(None) if !er_make_cold(&error) => Err(ErTree::from_top(error.er_make())),
            Err(None) => Err(missing(error)),
            Err(Some(source)) if !er_make_cold(&error) => Err(with_source(error.er_make(), source)),
            Err(Some(source)) => Err(context(error, source)),
        }
    }
}

#[cfg(feature = "macros")]
impl<T, F: Into<T>> ErBail<T, ErReady> for F {
    #[track_caller]
    fn er_bail(self) -> T {
        self.into()
    }
}
#[cfg(feature = "macros")]
impl<T, F: FnOnce() -> E, E: Into<T>> ErBail<T, (ErReady,)> for F {
    #[track_caller]
    fn er_bail(self) -> T {
        self().into()
    }
}
#[cfg(feature = "macros")]
impl<T, F, P, Form: ErForm> ErBail<T, (Form,)> for F
where
    T: ErBailTarget + From<ErTree<T::Error>>,
    T::Error: Error + ErBuildFrom<P, Form> + 'static,
    F: FnOnce(()) -> P,
{
    #[track_caller]
    fn er_bail(self) -> T {
        ErTree::from(T::Error::er_build_from(self(()))).into()
    }
}

#[cfg(feature = "macros")]
impl<T, P: fmt::Debug, Form: ErValueForm> ErBail<T, ((Form,),)> for P
where
    T: ErBailTarget + From<ErTree<T::Error>>,
    T::Error: Error + ErFromFields<P, Form> + 'static,
{
    #[inline]
    #[track_caller]
    fn er_bail(self) -> T {
        ErTree::from(T::Error::er_from_fields(self)).into()
    }
}

#[cfg(feature = "macros")]
impl<T, P, Form: ErForm> ErBailFields<T, Form> for P
where
    ErFieldInput<P>: ErFieldsFor<T::Error, Form>,
    T: ErBailTarget + From<ErTree<T::Error>>,
    T::Error: Error + ErBuildFrom<P, Form> + 'static,
{
    #[inline]
    #[track_caller]
    fn er_bail_fields(self) -> T {
        ErTree::from(T::Error::er_build_from(self)).into()
    }
}

impl<T, E: ErInput<Input>, Input> ErAllItem<(ErAllResult, Input)> for Result<T, E> {
    type Ok = T;

    #[track_caller]
    fn er_all_item(self) -> Result<T, ErBranch> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_er_input()),
        }
    }
}

impl<'a, T, E, Input> ErAllItem<(ErAllResult, Input)> for &'a Result<T, E>
where
    &'a E: ErInput<Input>,
{
    type Ok = &'a T;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch> {
        self.as_ref().er_all_item()
    }
}
impl<'a, T, E, Input> ErAllItem<(ErAllResult, Input)> for &'a mut Result<T, E>
where
    &'a E: ErInput<Input>,
{
    type Ok = &'a T;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch> {
        (&*self).er_all_item()
    }
}
impl<T: ErAllItem<Mode>, Mode> ErAllItem<(ErAllOption, Mode)> for Option<T> {
    type Ok = Option<T::Ok>;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch> {
        match self {
            Some(item) => item.er_all_item().map(Some),
            None => Ok(None),
        }
    }
}
impl<'a, T, Mode> ErAllItem<(ErAllOption, Mode)> for &'a Option<T>
where
    &'a T: ErAllItem<Mode>,
{
    type Ok = Option<<&'a T as ErAllItem<Mode>>::Ok>;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch> {
        self.as_ref().er_all_item()
    }
}
impl<'a, T, Mode> ErAllItem<(ErAllOption, Mode)> for &'a mut Option<T>
where
    &'a T: ErAllItem<Mode>,
{
    type Ok = Option<<&'a T as ErAllItem<Mode>>::Ok>;

    #[track_caller]
    fn er_all_item(self) -> Result<Self::Ok, ErBranch> {
        (&*self).er_all_item()
    }
}
impl<E: ErInput<Input>, Input> ErAllItem<Input> for E {
    type Ok = ();
    const ALWAYS_ERROR: bool = true;

    #[track_caller]
    fn er_all_item(self) -> Result<(), ErBranch> {
        Err(self.into_er_input())
    }
}
