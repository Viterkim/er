use crate::ErBoxedInput;
#[cfg(all(feature = "macros", any(er_unsync, target_has_atomic = "ptr")))]
use crate::ErSharedTree;
use crate::impls::tree::{build_tree, with_source};
use crate::internal::{ErInputMut, ErIntoError, ErWithFields, ErWithMutFields, caller_location};
use crate::{ErAllItem, ErAllResult, ErBranch, ErFlat, ErFlatExt, ErOptionInput};
#[cfg(feature = "macros")]
use crate::{
    ErBail, ErBailFields, ErBailTarget, ErBailValue, ErForm, ErFromFields, ErReady, ErValueForm,
};
use crate::{
    ErBorrowedPresentationExt, ErBoxError, ErContextExt, ErErrorContextExt, ErErrorExt,
    ErHoldsTree, ErInput, ErMake, ErPollExt, ErPresentationExt, ErReportError, ErResult,
    ErResultExt, ErSnapshot, ErSnapshotPresentationExt, ErSub, ErTree, ErValueExt, IntoErSnapshot,
    IntoErTree,
};
use alloc::boxed::Box;
use alloc::string::String;

use core::convert::Infallible;
use core::error::Error;
#[cfg(feature = "macros")]
use core::fmt;
use core::mem::needs_drop;
use core::task::Poll;

impl<T: ErInput<Input>, Mode, Input> ErErrorContextExt<Mode, Input> for T {}
impl<T: Into<ErBoxError>> ErErrorExt for T {}
impl ErErrorExt for ErBranch {}

#[cfg(not(er_unsync))]
impl ErErrorExt<ErBoxedInput> for Box<dyn Error> {}
#[cfg(er_unsync)]
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Send + Sync> {}
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Send> {}
impl ErErrorExt<ErBoxedInput> for Box<dyn Error + Sync> {}

impl<T, E, Mode, Input> ErContextExt<Mode, Input> for Result<T, E> {
    type Ok = T;
    type Err = E;

    // Needs the hint, LLVM doesn't always inline it and the Ok path pays.
    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
        E: ErInput<Input>,
    {
        match self {
            Ok(value) => Ok(value),
            // Only cheap stuff here, the rest goes cold so `.er()` stays fast. Lock errors go cold too, their guard
            // has to drop before your closure runs. Without the `const` a debug build compiles both arms every time.
            Err(source) if const { !needs_drop::<A>() && !<E as ErInput<Input>>::UNLOCKS } => {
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
                    sub: alloc::vec![ErSub::Branch(branch)].into(),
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
    fields: impl ErWithFields<E::Error, Fields: ErIntoError<A, Mode>>,
    source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields(source.er_input_error()).er_into_error();
    build_tree(error, source)
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context_with_mut<A, Mode, Input, E: ErInputMut<Input>>(
    fields: impl ErWithMutFields<E::Error, Fields: ErIntoError<A, Mode>>,
    mut source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields(source.er_input_error_mut()).er_into_error();
    build_tree(error, source)
}

#[cold]
#[inline(never)]
#[track_caller]
pub fn context_with_tree<A, Mode, Input, E: ErInput<Input>>(
    fields: impl ErWithFields<E, Fields: ErIntoError<A, Mode>>,
    source: E,
) -> ErTree<A>
where
    A: Error + 'static,
{
    let error = fields(&source).er_into_error();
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

impl<T, E, Mode, Input> ErPollExt<Mode, Input> for Poll<Result<T, E>> {
    type Ready<A> = ErResult<T, A>;
    type Err = E;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> Poll<ErResult<T, A>>
    where
        A: Error + 'static,
        E: ErInput<Input>,
    {
        match self {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Ok(value)) => Poll::Ready(Ok(value)),
            Poll::Ready(err @ Err(_)) => Poll::Ready(err.er(error)),
        }
    }
}
impl<T, E, Mode, Input> ErPollExt<Mode, Input> for Poll<Option<Result<T, E>>> {
    type Ready<A> = Option<ErResult<T, A>>;
    type Err = E;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> Poll<Option<ErResult<T, A>>>
    where
        A: Error + 'static,
        E: ErInput<Input>,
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

impl<'a, T, P: ErHoldsTree<Error: 'a> + ?Sized> ErBorrowedPresentationExt<'a> for Result<T, &'a P> {
    type Ok = T;
    type Err = P::Error;

    fn er_tree(self) -> Result<T, &'a ErTree<P::Error>> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(P::held_tree(error)),
        }
    }
}
impl<'a, T, P: ErHoldsTree<Error: 'a> + ?Sized> ErBorrowedPresentationExt<'a>
    for Result<T, &'a mut P>
{
    type Ok = T;
    type Err = P::Error;

    fn er_tree(self) -> Result<T, &'a ErTree<P::Error>> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(P::held_tree(error)),
        }
    }
}

impl<T, Mode> ErContextExt<Mode> for Option<T> {
    type Ok = T;
    type Err = Infallible;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self {
            Some(value) => Ok(value),
            None if const { !needs_drop::<A>() } => Err(ErTree::from_top(error.er_make())),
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
    type Err = Infallible;

    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<T, A>
    where
        A: Error + 'static,
    {
        match self.result {
            Ok(value) => Ok(value),
            Err(None) if const { !needs_drop::<A>() } => Err(ErTree::from_top(error.er_make())),
            Err(None) => Err(missing(error)),
            Err(Some(source)) if const { !needs_drop::<A>() } => {
                Err(with_source(error.er_make(), source))
            }
            Err(Some(source)) => Err(context(error, source)),
        }
    }
}

// Same priority on purpose, preferring the pair would quietly print the tree when a closure's type isn't known yet.
#[cfg(feature = "macros")]
macro_rules! bail_top {
    ($output:ty) => {
        #[diagnostic::do_not_recommend]
        impl<E: Error + 'static> ErBailValue<E, $output, ErReady> for i32 {
            #[track_caller]
            fn bail(self, input: E) -> $output {
                ErTree::from(input).into()
            }
        }

        #[diagnostic::do_not_recommend]
        impl<F: FnOnce() -> E, E: Error + 'static> ErBailValue<F, $output, (ErReady,)> for i32 {
            #[track_caller]
            fn bail(self, input: F) -> $output {
                ErTree::from(input()).into()
            }
        }
    };
}
#[cfg(feature = "macros")]
bail_top!(ErTree<E>);
#[cfg(feature = "macros")]
bail_top!((E, String));
#[cfg(all(feature = "macros", any(er_unsync, target_has_atomic = "ptr")))]
bail_top!(ErSharedTree<E>);

#[cfg(feature = "macros")]
#[diagnostic::do_not_recommend]
impl<P: ErBail<T, Mode>, T, Mode> ErBailValue<P, T, Mode> for u8 {
    #[track_caller]
    fn bail(self, input: P) -> T {
        input.er_bail()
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
    T::Error: Error + 'static,
    F: FnOnce(()) -> P,
    P: ErIntoError<T::Error, Form>,
{
    #[track_caller]
    fn er_bail(self) -> T {
        ErTree::from(self(()).er_into_error()).into()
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
impl<T, P: ErIntoError<T::Error, Form>, Form: ErForm> ErBailFields<T, Form> for P
where
    T: ErBailTarget + From<ErTree<T::Error>>,
    T::Error: Error + 'static,
{
    #[inline]
    #[track_caller]
    fn er_bail_fields(self) -> T {
        ErTree::from(self.er_into_error()).into()
    }
}

#[diagnostic::do_not_recommend]
impl<T, E: ErInput<Input>, Input> ErAllItem<(ErAllResult, Input)> for Result<T, E> {
    type Ok = T;
    type Err = E;
    type Input = Input;

    #[inline]
    fn er_all_item(self) -> Self {
        self
    }
}
#[diagnostic::do_not_recommend]
impl<'a, T, E, Input> ErAllItem<(ErAllResult, Input)> for &'a Result<T, E>
where
    &'a E: ErInput<Input>,
{
    type Ok = &'a T;
    type Err = &'a E;
    type Input = Input;

    #[inline]
    fn er_all_item(self) -> Result<&'a T, &'a E> {
        self.as_ref()
    }
}
#[diagnostic::do_not_recommend]
impl<'a, T, E, Input> ErAllItem<(ErAllResult, Input)> for &'a mut Result<T, E>
where
    &'a E: ErInput<Input>,
{
    type Ok = &'a T;
    type Err = &'a E;
    type Input = Input;

    #[inline]
    fn er_all_item(self) -> Result<&'a T, &'a E> {
        (*self).as_ref()
    }
}
#[diagnostic::do_not_recommend]
impl<E: ErInput<Input>, Input> ErAllItem<Input> for E {
    type Ok = ();
    type Err = E;
    type Input = Input;
    const ALWAYS_ERROR: bool = true;

    #[inline]
    fn er_all_item(self) -> Result<(), E> {
        Err(self)
    }
}
