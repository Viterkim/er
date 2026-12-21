#[cfg(feature = "macros")]
use crate::aggregate;
#[cfg(feature = "macros")]
use crate::internal::{ErBail, ErBailFields, ErBailTestTop, ErFields, ErReady};
#[cfg(feature = "macros")]
use crate::{ErAllItem, ErInput, ErNew, ErSub, ErTestFailure};
use crate::{ErBoxError, ErBranch, ErTree, IntoErTree};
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

// The macros pass a plain `0` so later code can infer the input type, the message stops rustc blaming `{integer}`.
#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "use an error or a Result of one as a sub error, not `{T}`",
    label = "`None` needs an error, like `find_user(id).er::<UserErr>(id)`",
    note = "if this is a `result.err()`, pass the whole `result`. With `.er(..)` on it you lose the error",
    note = "an `Option<Result<..>>` needs `.er_flat()` before the `.er(..)`",
    note = "for `Err(85)`, put the value on your own error first, like `status.er_val(StatusErr::new)`",
    note = "for `.join()` or `catch_unwind` use `reader.join().er_panic::<ReaderErr>(name)`, and `panic.er_panic_text()` if you only have the panic"
)]
pub trait ErAggregateItem<T, Mode> {
    type Ok;
    const ALWAYS_ERROR: bool;

    #[track_caller]
    fn item(self, input: T) -> Result<Self::Ok, ErBranch>;
}

#[cfg(feature = "macros")]
// er_all! needs the Ok type before integer fallback, for example when the next line calls text.len().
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

    #[inline]
    #[track_caller]
    pub fn __er_split<Tag, Kind, L>(self, list: L, tag: Tag) -> Result<T::Ok, L::Source>
    where
        Tag: ErAggregateItem<T, Kind, Ok = T::Ok>,
        L: aggregate::ErListItem<T, Tag, Kind>,
    {
        list.split(tag, self.0)
    }
}

#[cfg(feature = "macros")]
pub trait ErWrappedFallback<T>: Sized {
    #[track_caller]
    fn item<Tag: ErAggregateItem<T, ()>>(self, tag: Tag) -> Result<Tag::Ok, ErBranch>;

    #[inline]
    #[track_caller]
    fn __er_split<Tag: ErAggregateItem<T, ()>>(
        self,
        _: i32,
        tag: Tag,
    ) -> Result<Tag::Ok, ErBranch> {
        self.item(tag)
    }
}

#[cfg(feature = "macros")]
impl<T> ErWrappedFallback<T> for ErMacroItem<T, ()> {
    #[track_caller]
    fn item<Tag: ErAggregateItem<T, ()>>(self, tag: Tag) -> Result<Tag::Ok, ErBranch> {
        tag.item(self.0)
    }
}

#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "the items in `{I}` should be errors or Results of them",
    label = "`None` needs an error, like `find_user(id).er::<UserErr>(id)`",
    note = "if this is a `result.err()`, pass the whole `result`. With `.er(..)` on it you lose the error",
    note = "an `Option<Result<..>>` needs `.er_flat()` before the `.er(..)`",
    note = "for `Err(85)`, put the value on your own error first, like `status.er_val(StatusErr::new)`",
    note = "for `.join()` or `catch_unwind` use `reader.join().er_panic::<ReaderErr>(name)`, and `panic.er_panic_text()` if you only have the panic"
)]
pub trait ErAggregateAdd<I, Mode> {
    #[track_caller]
    fn add(self, branches: &mut Vec<ErSub>, items: I);
}

#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "use `er_assert_err!(result)` without a pattern for `{Self}`",
    label = "like `assert_eq!(er_assert_err!(status), 85)`",
    note = "the test should return `ErTest`. The pattern form returns `()`"
)]
pub trait ErAssertInput<Tag, Input, Top: ?Sized> {
    fn top(&self, tag: Tag, top: PhantomData<Top>) -> &Top;

    #[track_caller]
    fn wrong(self, tag: Tag, expected: &'static str) -> ErTestFailure;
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

#[cfg(feature = "macros")]
#[diagnostic::on_unimplemented(
    message = "use your error's fields in order or a finished error in `er_bail!`, not `{P}`",
    label = "like `er_bail!((path, port))`, leave out `#[er(src_location)]` and trailing `#[er(default)]` fields",
    note = "a foreign error goes below yours, `er_bail!((path, port), error)`",
    note = "a field without `Debug` should go in a closure, `er_bail!(|_| (path, token))`"
)]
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
#[diagnostic::do_not_recommend]
impl<P: ErBailTestTop<Mode, i32>, Kind, Mode> ErBailValue<P, ErTestFailure, Mode> for (i32, Kind) {
    #[track_caller]
    fn bail(self, input: P) -> ErTestFailure {
        ErTestFailure::new(input.into_test_branch(0))
    }
}

// Same priority on purpose, preferring the pair would quietly print the tree when a closure's type isn't known yet.
#[cfg(feature = "macros")]
macro_rules! bail_top {
    ($output:ty) => {
        #[diagnostic::do_not_recommend]
        impl<E: Error + 'static> ErBailValue<E, $output, ErReady> for (i32, ErReady) {
            #[track_caller]
            fn bail(self, input: E) -> $output {
                ErTree::from(input).into()
            }
        }

        #[diagnostic::do_not_recommend]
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
#[diagnostic::do_not_recommend]
impl<P: ErBail<T, Mode>, T, Mode> ErBailValue<P, T, Mode> for (u8, ErReady) {
    #[track_caller]
    fn bail(self, input: P) -> T {
        input.er_bail()
    }
}

#[cfg(feature = "macros")]
#[diagnostic::do_not_recommend]
impl<P: ErBailFields<T, Mode>, T, Mode> ErBailValue<P, T, Mode> for (u8, ErFields) {
    #[track_caller]
    fn bail(self, input: P) -> T {
        input.er_bail_fields()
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
