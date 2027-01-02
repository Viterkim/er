use crate::impls::branch;
#[cfg(feature = "macros")]
use crate::internal::ErNew;
use crate::{ErAllItem, ErBranch, ErInput, ErSub, ErTree};
#[cfg(feature = "macros")]
use crate::{ErFields, ErForm, ErIntoError, ErMake, ErReady, ErReportError, ErResult, ErSnapshot};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque},
    vec::Vec,
};
#[cfg(feature = "macros")]
use core::{borrow::Borrow, fmt, mem};
use core::{
    error::Error,
    iter::{Once, once},
};

// Batch macros evaluate the whole top expression on failure, so even an owned field is lazy.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "use your error's fields in order, or a finished error",
    label = "like `(path, 85)`, or `MyErr::bad_port(85)` for an enum"
)]
pub trait ErBatchTop<A, Mode> {
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A>;
}
#[cfg(feature = "macros")]
impl<E: Error + 'static> ErNew<E> {
    #[doc(hidden)]
    // Looks like the trait does the same, but Rust takes this one first. Without it `er_all!(BatchErr, [..])?` in a test wants the type.
    #[track_caller]
    pub fn into_batch_top(self) -> ErTree<E> {
        ErTree::from_top(self.0)
    }
}
#[cfg(feature = "macros")]
impl<A, P: fmt::Debug + ErIntoError<A, Form>, Form: ErForm> ErBatchTop<A, (Form,)> for ErNew<P> {
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(self.0.er_into_error())
    }
}
#[cfg(feature = "macros")]
impl<A, F: FnOnce() -> P + ErMake<A, Mode>, P, Mode> ErBatchTop<A, (ErReady, Mode)> for ErNew<F> {
    #[inline]
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(self.0.er_make())
    }
}
#[cfg(feature = "macros")]
impl<A, F: FnOnce(()) -> P + ErMake<A, Mode>, P, Mode> ErBatchTop<A, (ErFields, Mode)>
    for ErNew<F>
{
    #[inline]
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(self.0.er_make())
    }
}

#[diagnostic::on_unimplemented(
    message = "use errors, Results, an iterator or a Vec here, not `{Self}`",
    label = "for fields, use `er_bail!((path, line))` or `er_new!((path, line))`",
    note = "if this is a `result.err()`, pass the whole `result`. With `.er(..)` on it you lose the error",
    note = "any other `Option` needs an error for `None`, like `find_user(id).er::<UserErr>(id)`",
    note = "use `.into_iter()` for other collections",
    note = "a panic is `panic.er_panic_text()`"
)]
#[cfg_attr(
    not(er_unsync),
    diagnostic::on_unimplemented(
        note = "in a function that takes any error, use `error: impl IntoErBranch`, or `E: Error + Send + Sync + 'static` for a generic `E`"
    )
)]
#[cfg_attr(
    er_unsync,
    diagnostic::on_unimplemented(
        note = "in a function that takes any error, use `error: impl IntoErBranch`, or `E: Error + 'static` for a generic `E`"
    )
)]
#[doc(hidden)]
pub trait ErAggregateItems<Kind> {
    type Item;
    type Iter: Iterator<Item = Self::Item>;

    fn er_items(self) -> Self::Iter;
}

pub struct ErItemsSingle;
impl<I: ErInput<Input>, Input> ErAggregateItems<(ErItemsSingle, Input)> for I {
    type Item = I;
    type Iter = Once<I>;

    fn er_items(self) -> Self::Iter {
        once(self)
    }
}

pub struct ErItemsIter;
impl<I: Iterator> ErAggregateItems<ErItemsIter> for I {
    type Item = I::Item;
    type Iter = I;

    fn er_items(self) -> Self::Iter {
        self
    }
}
impl<T, E> ErAggregateItems<()> for Result<T, E> {
    type Item = Self;
    type Iter = Once<Self>;

    fn er_items(self) -> Self::Iter {
        once(self)
    }
}
impl<'a, T, E> ErAggregateItems<()> for &'a Result<T, E> {
    type Item = Result<&'a T, &'a E>;
    type Iter = Once<Self::Item>;

    fn er_items(self) -> Self::Iter {
        once(self.as_ref())
    }
}
impl<'a, T, E> ErAggregateItems<()> for &'a mut Result<T, E> {
    type Item = Result<&'a T, &'a E>;
    type Iter = Once<Self::Item>;

    fn er_items(self) -> Self::Iter {
        (&*self).er_items()
    }
}

macro_rules! collections {
    ($(($($generic:tt)*) $ty:ty),* $(,)?) => {$(
        collections!(@impl ($($generic)*) $ty);
        collections!(@impl ('a, $($generic)*) &'a $ty);
        collections!(@impl ('a, $($generic)*) &'a mut $ty);
    )*};
    (@impl ($($generic:tt)*) $ty:ty) => {
        impl<$($generic)*> ErAggregateItems<()> for $ty
        where
            Self: IntoIterator,
        {
            type Item = <Self as IntoIterator>::Item;
            type Iter = <Self as IntoIterator>::IntoIter;

            fn er_items(self) -> Self::Iter {
                self.into_iter()
            }
        }
    };
}

// A blanket IntoIterator impl would make a bare Result feed us its Ok value.
collections!(
    (T, const N: usize) [T; N],
    (T) Box<[T]>,
    (T) Vec<T>,
    (T) VecDeque<T>,
    (T) LinkedList<T>,
    (T) BinaryHeap<T>,
    (T) BTreeSet<T>,
    (K, V) BTreeMap<K, V>,
);
collections!(@impl ('a, T) &'a [T]);
collections!(@impl ('a, T) &'a mut [T]);

#[doc(hidden)]
#[track_caller]
#[inline(always)]
pub fn tree_from_branches<A: Error + 'static>(
    mut branches: Vec<ErSub>,
    mut top: ErTree<A>,
) -> ErTree<A> {
    branch::append_sub(&mut top.sub, &mut branches);
    top
}

/// One item in a list of up to four.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[inline(always)]
#[track_caller]
pub fn push_result<R: ErAllItem<Mode>, Mode>(
    item: R,
    branches: &mut Vec<ErSub>,
    remaining: usize,
) -> Option<R::Ok> {
    match item.er_all_item() {
        Ok(value) => Some(value),
        Err(error) => {
            add_error(branches, error, remaining);
            None
        }
    }
}

/// An item in a longer list, boxed right away.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[inline]
#[track_caller]
pub fn branch_item<R: ErAllItem<Mode, Ok = T>, T, Mode>(item: R) -> Result<T, ErBranch> {
    match item.er_all_item() {
        Ok(value) => Ok(value),
        Err(error) => Err(error.into_er_input()),
    }
}

/// `er_until_ok!` with a Vec or an iterator.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[track_caller]
pub fn gather_until_ok<I, R, Mode, T, E>(items: I) -> (Option<R::Ok>, Vec<ErSub>)
where
    I: Iterator<Item = R>,
    R: ErAllItem<Mode> + Borrow<Result<T, E>>, // A list of errors can never have an Ok in it
{
    let mut branches = Vec::new();

    for item in items {
        match item.er_all_item() {
            Ok(value) => return (Some(value), branches),
            // A normal push leaves room for the next failure too, `push_branch` only makes room for one.
            Err(error) => branches.push(ErSub::Branch(error.into_er_input())),
        }
    }

    (None, branches)
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub fn until_ok<T, A: ErReportError<Input>, Input>(
    found: Option<T>,
    tree: ErTree<A>,
) -> ErResult<(T, Option<ErSnapshot>), A> {
    match found {
        Some(value) => Ok((value, Some(tree.er_snapshot()))),
        None => Err(tree),
    }
}

#[cfg(feature = "macros")]
fn with_hint<T>(count: usize) -> Vec<T> {
    // A million results can still have just one error in them, so don't ask for all of it.
    let limit = 16 * 1024 / mem::size_of::<T>().max(1);
    Vec::with_capacity(count.min(limit))
}

/// `er_all!` with a Vec or an iterator.
// Twice as fast for a couple of items when it's inlined.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[track_caller]
#[inline(always)]
pub fn gather_values<I, R, Mode>(mut items: I) -> (Vec<R::Ok>, Vec<ErSub>)
where
    I: Iterator<Item = R>,
    R: ErAllItem<Mode>,
{
    let mut values = Vec::new();
    let mut branches = Vec::new();
    let count = items.size_hint().0;

    // Only reserve space for what the first result is, Ok or Err (the other Vec may stay empty).
    let Some(first) = items.next() else {
        return (values, branches);
    };
    match branch_item(first) {
        Ok(value) => {
            values = with_hint(count);
            values.push(value);
        }
        Err(branch) => {
            branches = with_hint(count);
            push_branch(&mut branches, branch);
        }
    }

    // A loop and not `map`, a closure would cut off `#[track_caller]`.
    for item in items {
        match branch_item(item) {
            Ok(value) => values.push(value),
            Err(branch) => push_branch(&mut branches, branch),
        }
    }

    (values, branches)
}

// Inlined on purpose, the branch goes straight into the Vec.
#[inline(always)]
fn push_branch(branches: &mut Vec<ErSub>, branch: ErBranch) {
    if branches.len() == branches.capacity() {
        push_growing(branches, branch);
    } else {
        branches.push(ErSub::Branch(branch));
    }
}

#[inline(never)]
fn reserve_branches_count(branches: &mut Vec<ErSub>, count: usize) {
    if branches.capacity() == 0 {
        *branches = Vec::with_capacity(count);
    } else {
        branches.reserve(count);
    }
}

#[cold]
#[inline(never)]
fn push_growing(branches: &mut Vec<ErSub>, branch: ErBranch) {
    if branches.is_empty() {
        *branches = alloc::vec![ErSub::Branch(branch)];
    } else {
        branches.push(ErSub::Branch(branch));
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
#[inline]
#[track_caller]
pub fn add_item<R: ErAllItem<Mode>, Mode>(branches: &mut Vec<ErSub>, item: R) {
    if let Err(error) = item.er_all_item() {
        add_error(branches, error, 1);
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
#[inline(never)]
#[track_caller]
pub fn add_error<E: ErInput<I>, I>(branches: &mut Vec<ErSub>, error: E, remaining: usize) {
    if branches.len() == branches.capacity() {
        reserve_branches_count(branches, remaining);
    }

    push_branch(branches, error.into_er_input());
}

#[cfg(feature = "macros")]
#[doc(hidden)]
pub fn gather_branches(items: &mut [Result<(), ErBranch>]) -> Vec<ErSub> {
    let mut branches = Vec::new();
    add_branches(&mut branches, items);
    branches
}

#[cfg(feature = "macros")]
#[inline(never)]
#[doc(hidden)]
pub fn add_branches(branches: &mut Vec<ErSub>, items: &mut [Result<(), ErBranch>]) {
    let mut items = items.iter_mut();
    while let Some(item) = items.find(|item| item.is_err()) {
        let Err(branch) = mem::replace(item, Ok(())) else {
            continue;
        };

        if branches.len() == branches.capacity() {
            reserve_branches(branches, items.as_slice());
        }

        branches.push(ErSub::Branch(branch));
    }
}

#[cfg(feature = "macros")]
#[cold]
#[inline(never)]
fn reserve_branches(branches: &mut Vec<ErSub>, remaining: &[Result<(), ErBranch>]) {
    let count = 1 + remaining.iter().filter(|item| item.is_err()).count();
    if branches.is_empty() {
        branches.reserve_exact(count);
    } else {
        branches.reserve(count);
    }
}

#[track_caller]
pub fn append<R: ErAllItem<Mode>, Mode, Kind>(
    branches: &mut Vec<ErSub>,
    results: impl ErAggregateItems<Kind, Item = R>,
) {
    let results = results.er_items();
    if R::ALWAYS_ERROR {
        // Even reserving 1 is faster for `er_bail!(top, cause)`, but not in an `.er_add()` loop that still has room.
        let count = results.size_hint().0;
        if count > branches.capacity() - branches.len() {
            reserve_branches_count(branches, count);
        }
    }

    for result in results {
        if let Err(error) = result.er_all_item() {
            push_branch(branches, error.into_er_input());
        }
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
#[track_caller]
pub fn all_results_1<A>(result: Result<A, ErBranch>) -> Result<(A,), Vec<ErSub>> {
    match result {
        Ok(value) => Ok((value,)),
        Err(branch) => Err(alloc::vec![ErSub::Branch(branch)]),
    }
}

macro_rules! all_values {
    ($($name:ident: $($value:ident $result:ident),+;)+) => {$(
        #[cfg(feature = "macros")]
        #[doc(hidden)]
        #[inline(always)]
        pub fn $name<$($value),+>($($result: Option<$value>),+) -> Option<($($value,)+)> {
            match ($($result,)+) {
                ($(Some($result),)+) => Some(($($result,)+)),
                _ => None,
            }
        }
    )+};
}

all_values! {
    all_values_2: A a, B b;
    all_values_3: A a, B b, C c;
    all_values_4: A a, B b, C c, D d;
}

macro_rules! all_results {
    ($($name:ident: $($value:ident $result:ident),+;)+) => {$(
        #[cfg(feature = "macros")]
        #[doc(hidden)]
        #[track_caller]
        #[inline]
        #[allow(clippy::too_many_arguments)]
        pub fn $name<$($value),+>(
            $($result: Result<$value, ErBranch>),+
        ) -> Result<($($value,)+), Vec<ErSub>> {
            match ($($result,)+) {
                ($(Ok($result),)+) => Ok(($($result,)+)),
                ($($result,)+) => Err(gather_branches(&mut [$($result.map(drop)),+])),
            }
        }
    )+};
}

all_results! {
    all_results_5: A a, B b, C c, D d, E e;
    all_results_6: A a, B b, C c, D d, E e, F f;
    all_results_7: A a, B b, C c, D d, E e, F f, G g;
    all_results_8: A a, B b, C c, D d, E e, F f, G g, H h;
    all_results_9: A a, B b, C c, D d, E e, F f, G g, H h, I i;
    all_results_10: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j;
    all_results_11: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k;
    all_results_12: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k, L l;
}
