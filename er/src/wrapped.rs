#[cfg(feature = "macros")]
use crate::aggregate;
#[cfg(feature = "macros")]
use crate::impls::testing::expect_error;
#[cfg(feature = "macros")]
use crate::internal::{ErBail, ErBailFields, ErBailTestTop, ErFields, ErReady};
#[cfg(feature = "macros")]
use crate::{ErAllItem, ErSub, ErTestFailure};
use crate::{ErBoxError, ErBranch, ErTree, IntoErTree};
#[cfg(feature = "macros")]
use crate::{ErResultExt, ErTest};
#[cfg(feature = "macros")]
use alloc::string::String;
#[cfg(feature = "macros")]
use alloc::vec::Vec;
use core::error::Error;
#[cfg(feature = "macros")]
use core::marker::PhantomData;

/// An error that owns a tree but also implements `Error`, or a Result that may hold one.
#[doc(hidden)]
pub trait ErWrappedItem {
    type Ok;

    #[track_caller]
    fn er_wrapped_item(self) -> Result<Self::Ok, ErBranch>;
}

// The macros pass an unsuffixed 0. Rust infers u8 for ordinary inputs and defaults to
// i32 when both impls fit a std_error Wrap. This lets later code infer the input type.
// Without its own message, a bad item reports `{integer}` as the culprit.
#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "can't add a `{T}` as a sub error",
    label = "needs an error, a tree, or a Result or Option of one",
    note = "turn a plain value like `Err(85)` into your own error first with `.er_val(|v| v)`"
)]
pub trait ErAggregateItem<T, Mode> {
    type Ok;
    const ALWAYS_ERROR: bool;

    #[track_caller]
    fn item(self, input: T) -> Result<Self::Ok, ErBranch>;
}

#[cfg(feature = "macros")]
// er_try! needs the Ok type before integer fallback, for example when the next line calls text.len().
pub struct ErMacroItem<T, Mode>(pub T, pub PhantomData<Mode>);

#[cfg(feature = "macros")]
impl<T: ErAllItem<Mode>, Mode> ErMacroItem<T, Mode> {
    #[track_caller]
    pub fn item<Kind>(
        self,
        tag: impl ErAggregateItem<T, Kind, Ok = T::Ok>,
    ) -> Result<T::Ok, ErBranch> {
        tag.item(self.0)
    }
}

#[cfg(feature = "macros")]
pub trait ErWrappedFallback {
    type Ok;

    #[track_caller]
    fn item(self, tag: i32) -> Result<Self::Ok, ErBranch>;
}

#[cfg(feature = "macros")]
impl<T: ErWrappedItem> ErWrappedFallback for ErMacroItem<T, ()> {
    type Ok = T::Ok;

    #[track_caller]
    fn item(self, _: i32) -> Result<T::Ok, ErBranch> {
        self.0.er_wrapped_item()
    }
}

#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "can't add the items of `{I}` as sub errors",
    label = "each item needs to be an error, a tree, or a Result or Option of one",
    note = "turn a plain value like `Err(85)` into your own error first with `.er_val(|v| v)`"
)]
pub trait ErAggregateAdd<I, Mode> {
    #[track_caller]
    fn add(self, branches: &mut Vec<ErSub>, items: I);
}

#[cfg(feature = "macros")]
pub struct ErAssertValue<T>(pub T);

#[cfg(feature = "macros")]
pub trait ErAssertInput<R, Input> {
    type Error;

    #[track_caller]
    fn test_err(self, result: R) -> ErTest<ErAssertValue<Self::Error>>;
}

// Ordinary ErResults already know how to keep their trees. Only std_error Wraps also look like plain errors.
pub trait WrappedTree {
    type Error;

    fn into_wrapped_tree(self) -> ErTree<Self::Error>;
}
impl<E: Error + IntoErTree> WrappedTree for E {
    type Error = E::Error;

    fn into_wrapped_tree(self) -> ErTree<Self::Error> {
        self.into_er_tree()
    }
}
impl<E: WrappedTree> ErWrappedItem for E
where
    E::Error: Error + Into<ErBoxError> + 'static,
{
    type Ok = ();

    #[track_caller]
    fn er_wrapped_item(self) -> Result<(), ErBranch> {
        Err(self.into_wrapped_tree().into_er_branch())
    }
}
impl<T, E: WrappedTree> ErWrappedItem for Result<T, E>
where
    E::Error: Error + Into<ErBoxError> + 'static,
{
    type Ok = T;

    #[track_caller]
    fn er_wrapped_item(self) -> Result<T, ErBranch> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_wrapped_tree().into_er_branch()),
        }
    }
}
impl<T: ErWrappedItem> ErWrappedItem for Option<T> {
    type Ok = Option<T::Ok>;

    #[track_caller]
    fn er_wrapped_item(self) -> Result<Self::Ok, ErBranch> {
        match self {
            Some(item) => item.er_wrapped_item().map(Some),
            None => Ok(None),
        }
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBailValue<P, T, Mode> {
    #[track_caller]
    fn bail(self, input: P) -> T;
}

#[cfg(feature = "macros")]
impl<P: WrappedTree> ErBailTestTop<(), i32> for P
where
    P::Error: Error + Into<ErBoxError> + 'static,
{
    #[track_caller]
    fn into_test_branch(self, _: i32) -> ErBranch {
        self.into_wrapped_tree().into_er_branch()
    }
}

#[cfg(feature = "macros")]
impl<F: FnOnce() -> P, P: ErBailTestTop<Mode, i32>, Mode> ErBailTestTop<(ErReady, Mode), i32>
    for F
{
    #[track_caller]
    fn into_test_branch(self, tag: i32) -> ErBranch {
        self().into_test_branch(tag)
    }
}

#[cfg(feature = "macros")]
impl<P: ErBailTestTop<Mode, i32>, Kind, Mode> ErBailValue<P, ErTestFailure, Mode> for (i32, Kind) {
    #[track_caller]
    fn bail(self, input: P) -> ErTestFailure {
        ErTestFailure::new(input.into_test_branch(0))
    }
}

// Both outputs need the same priority. Preferring the pair would silently render the tree
// when a closure's return type is still unknown.
#[cfg(feature = "macros")]
macro_rules! bail_top {
    ($output:ty) => {
        impl<E: Error + 'static> ErBailValue<E, $output, ErReady> for (i32, ErReady) {
            #[track_caller]
            fn bail(self, input: E) -> $output {
                ErTree::from(input).into()
            }
        }

        impl<F: FnOnce() -> E, E: Error + 'static> ErBailValue<F, $output, (ErReady,)>
            for (i32, ErReady)
        {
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

#[cfg(feature = "macros")]
impl<P: ErBail<T, Mode>, T, Mode> ErBailValue<P, T, Mode> for (u8, ErReady) {
    #[track_caller]
    fn bail(self, input: P) -> T {
        input.er_bail()
    }
}

#[cfg(feature = "macros")]
impl<P: ErBailFields<T, Mode>, T, Mode> ErBailValue<P, T, Mode> for (u8, ErFields) {
    #[track_caller]
    fn bail(self, input: P) -> T {
        input.er_bail_fields()
    }
}

#[cfg(feature = "macros")]
impl<T, E: WrappedTree> ErAssertInput<Result<T, E>, ()> for i32
where
    E::Error: Error + Into<ErBoxError> + 'static,
{
    type Error = ErTree<E::Error>;

    #[track_caller]
    fn test_err(self, result: Result<T, E>) -> ErTest<ErAssertValue<Self::Error>> {
        let result = match result {
            Ok(value) => Ok(value),
            Err(error) => Err(error.into_wrapped_tree()),
        };

        expect_error(result).map(ErAssertValue)
    }
}

#[cfg(feature = "macros")]
impl<R: ErResultExt<Input>, Input> ErAssertInput<R, Input> for u8 {
    type Error = R::Err;

    #[track_caller]
    fn test_err(self, result: R) -> ErTest<ErAssertValue<Self::Error>> {
        expect_error(result.er_result_input()).map(ErAssertValue)
    }
}

#[cfg(feature = "macros")]
impl<T: ErWrappedItem> ErAggregateItem<T, ()> for i32 {
    type Ok = T::Ok;
    const ALWAYS_ERROR: bool = false;

    #[track_caller]
    fn item(self, input: T) -> Result<Self::Ok, ErBranch> {
        input.er_wrapped_item()
    }
}

#[cfg(feature = "macros")]
impl<T: ErAllItem<Mode>, Mode> ErAggregateItem<T, Mode> for u8 {
    type Ok = T::Ok;
    const ALWAYS_ERROR: bool = T::ALWAYS_ERROR;

    #[track_caller]
    fn item(self, input: T) -> Result<Self::Ok, ErBranch> {
        input.er_all_item()
    }
}

#[cfg(feature = "macros")]
impl<I: Iterator> ErAggregateAdd<I, ()> for i32
where
    I::Item: ErWrappedItem,
{
    #[track_caller]
    fn add(self, branches: &mut Vec<ErSub>, items: I) {
        aggregate::append(branches, items.map(ErWrappedItem::er_wrapped_item));
    }
}

#[cfg(feature = "macros")]
impl<I: Iterator, Mode> ErAggregateAdd<I, Mode> for u8
where
    I::Item: ErAllItem<Mode>,
{
    #[inline]
    #[track_caller]
    fn add(self, branches: &mut Vec<ErSub>, items: I) {
        aggregate::append(branches, items);
    }
}
