use crate::impls::branch;
#[cfg(feature = "macros")]
use crate::internal::ErAggregateItem;
use crate::{ErAllItem, ErBranch, ErInput, ErSub, ErTree};
#[cfg(feature = "macros")]
use crate::{ErBuildFrom, ErFieldInput, ErFields, ErFieldsFor, ErForm, ErMake, ErReady};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque},
    vec::Vec,
};
use core::{
    error::Error,
    iter::{Once, once},
};
#[cfg(feature = "macros")]
use core::{fmt, mem};

// Batch macros evaluate the whole top expression on failure, so even an owned field is lazy.
#[cfg(feature = "macros")]
#[doc(hidden)]
pub trait ErBatchTop<A, Mode> {
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A>;
}
#[cfg(feature = "macros")]
impl<A, P: fmt::Debug, Form: ErForm> ErBatchTop<A, (Form,)> for P
where
    ErFieldInput<P>: ErFieldsFor<A, Form>,
    A: ErBuildFrom<P, Form>,
{
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(A::er_build_from(self))
    }
}
#[cfg(feature = "macros")]
impl<A, F: FnOnce() -> P + ErMake<A, Mode>, P, Mode> ErBatchTop<A, (ErReady, Mode)> for F {
    #[inline]
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(self.er_make())
    }
}
#[cfg(feature = "macros")]
impl<A, F: FnOnce(()) -> P + ErMake<A, Mode>, P, Mode> ErBatchTop<A, (ErFields, Mode)> for F {
    #[inline]
    #[track_caller]
    fn into_batch_top(self) -> ErTree<A> {
        ErTree::from_top(self.er_make())
    }
}

#[diagnostic::on_unimplemented(
    message = "can't collect errors from `{Self}`",
    label = "pass an error, a Result, an iterator or a collection like Vec",
    note = "for other collections, pass their iterator with `.into_iter()`"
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
    (T) Option<T>,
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
pub fn tree_from_branches<A: Error + 'static>(
    mut branches: Vec<ErSub>,
    mut top: ErTree<A>,
) -> ErTree<A> {
    branch::append_sub(&mut top.sub, &mut branches);
    top
}

/// `er_all!` over an iterable. An iterator of bare errors has no Ok to skip, so its size hint is the branch count.
#[cfg(feature = "macros")]
#[doc(hidden)]
#[track_caller]
pub fn gather_items<I, Tag, Mode>(tag: Tag, results: I) -> Vec<ErSub>
where
    I: Iterator,
    Tag: ErAggregateItem<I::Item, Mode> + Copy,
{
    let mut results = results;
    let mut branches = if Tag::ALWAYS_ERROR {
        Vec::with_capacity(results.size_hint().0)
    } else {
        // A loop and not `find_map`, a closure would cut off `#[track_caller]` for the first failure only.
        let first = loop {
            match results.next() {
                Some(item) => {
                    if let Err(branch) = tag.item(item) {
                        break branch;
                    }
                }
                None => return Vec::new(),
            }
        };
        alloc::vec![ErSub::Branch(first)]
    };

    for result in results {
        if let Err(branch) = tag.item(result) {
            push_branch(&mut branches, branch);
        }
    }

    branches
}

#[inline(never)]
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
        branches.reserve_exact(count);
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
        reserve_branches_count(branches, results.size_hint().0);
    }

    for result in results {
        if let Err(branch) = result.er_all_item() {
            push_branch(branches, branch);
        }
    }
}

#[cfg(feature = "macros")]
#[doc(hidden)]
#[track_caller]
pub fn try_all_1<A>(result: Result<A, ErBranch>) -> Result<(A,), Vec<ErSub>> {
    match result {
        Ok(value) => Ok((value,)),
        Err(branch) => Err(alloc::vec![ErSub::Branch(branch)]),
    }
}

macro_rules! try_all {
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

try_all! {
    try_all_2: A a, B b;
    try_all_3: A a, B b, C c;
    try_all_4: A a, B b, C c, D d;
    try_all_5: A a, B b, C c, D d, E e;
    try_all_6: A a, B b, C c, D d, E e, F f;
    try_all_7: A a, B b, C c, D d, E e, F f, G g;
    try_all_8: A a, B b, C c, D d, E e, F f, G g, H h;
    try_all_9: A a, B b, C c, D d, E e, F f, G g, H h, I i;
    try_all_10: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j;
    try_all_11: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k;
    try_all_12: A a, B b, C c, D d, E e, F f, G g, H h, I i, J j, K k, L l;
}
