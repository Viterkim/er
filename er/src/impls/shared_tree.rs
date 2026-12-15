use crate::impls::{
    branch::{StoredError, append_sub},
    tree::with_source,
};
use crate::walk::ErBranches;
use crate::{
    ErBoxError, ErBoxedInput, ErBoxedTreeExt, ErBranch, ErErrorExt, ErFindAll, ErForm, ErInput,
    ErIntoError, ErReportError, ErSaveInput, ErSavedResult, ErSharedTree, ErSharedTreeRefExt,
    ErSnapshot, ErSub, ErTree, ErValue, ErValueStorage, ErWithFields, IntoErBranch, IntoErSnapshot,
};
#[cfg(er_unsync)]
use alloc::rc::Rc as Shared;
#[cfg(not(er_unsync))]
use alloc::sync::Arc as Shared;
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{any::TypeId, error::Error, ops::Deref, ptr};

/// An error that can go in a shared tree.
#[cfg(not(er_unsync))]
#[doc(hidden)]
pub trait ErShareable: Error + Send + Sync + 'static {}
#[cfg(not(er_unsync))]
impl<E: Error + Send + Sync + 'static> ErShareable for E {}

/// An error that can go in a shared tree.
#[cfg(er_unsync)]
#[doc(hidden)]
pub trait ErShareable: Error + 'static {}
#[cfg(er_unsync)]
impl<E: Error + 'static> ErShareable for E {}

trait ErSharedRoot {
    fn view(&self) -> (&StoredError, &[ErSub]);

    fn into_sub(self: Shared<Self>) -> Vec<ErSub>;
}
impl<E: ErShareable> ErSharedRoot for ErTree<E> {
    fn view(&self) -> (&StoredError, &[ErSub]) {
        (&self.top, &self.sub)
    }

    fn into_sub(self: Shared<Self>) -> Vec<ErSub> {
        Shared::into_inner(self).map_or_else(Vec::new, tree_sub)
    }
}

/// Keep the items in a local so they still drop if the top panics in its destructor.
fn tree_sub<E>(tree: ErTree<E>) -> Vec<ErSub> {
    let ErTree { top, sub, .. } = tree;

    drop(top);

    sub
}

#[cfg(not(er_unsync))]
type Root = dyn ErSharedRoot + Send + Sync;
#[cfg(er_unsync)]
type Root = dyn ErSharedRoot;

#[cfg(not(er_unsync))]
trait BoxedShareable: ErReportError<ErBoxedInput> + Send + Sync + Sized {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot;
}
#[cfg(not(er_unsync))]
impl BoxedShareable for ErBoxError {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot {
        SharedRoot::Boxed(tree)
    }
}

#[cfg(er_unsync)]
trait BoxedShareable: ErReportError<ErBoxedInput> + Sized {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot;
}
#[cfg(er_unsync)]
impl BoxedShareable for ErBoxError {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot {
        SharedRoot::Boxed(tree)
    }
}
#[cfg(er_unsync)]
impl BoxedShareable for Box<dyn Error + Send + Sync + 'static> {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot {
        SharedRoot::BoxedSendSync(tree)
    }
}
#[cfg(er_unsync)]
impl BoxedShareable for Box<dyn Error + Send + 'static> {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot {
        SharedRoot::BoxedSend(tree)
    }
}
#[cfg(er_unsync)]
impl BoxedShareable for Box<dyn Error + Sync + 'static> {
    fn into_shared_root(tree: Shared<ErTree<Self>>) -> SharedRoot {
        SharedRoot::BoxedSync(tree)
    }
}

enum SharedRoot {
    Typed(Shared<Root>),
    Boxed(Shared<ErTree<ErBoxError>>),
    #[cfg(er_unsync)]
    BoxedSendSync(Shared<ErTree<Box<dyn Error + Send + Sync + 'static>>>),
    #[cfg(er_unsync)]
    BoxedSend(Shared<ErTree<Box<dyn Error + Send + 'static>>>),
    #[cfg(er_unsync)]
    BoxedSync(Shared<ErTree<Box<dyn Error + Sync + 'static>>>),
}
impl SharedRoot {
    fn view(&self) -> (&StoredError, &[ErSub]) {
        match self {
            Self::Typed(root) => root.view(),
            Self::Boxed(tree) => (&*tree.top, &tree.sub),
            #[cfg(er_unsync)]
            Self::BoxedSendSync(tree) => (&*tree.top, &tree.sub),
            #[cfg(er_unsync)]
            Self::BoxedSend(tree) => (&*tree.top, &tree.sub),
            #[cfg(er_unsync)]
            Self::BoxedSync(tree) => (&*tree.top, &tree.sub),
        }
    }

    fn into_sub(self) -> Vec<ErSub> {
        match self {
            Self::Typed(root) => root.into_sub(),
            Self::Boxed(tree) => Shared::into_inner(tree).map_or_else(Vec::new, tree_sub),
            #[cfg(er_unsync)]
            Self::BoxedSendSync(tree) => Shared::into_inner(tree).map_or_else(Vec::new, tree_sub),
            #[cfg(er_unsync)]
            Self::BoxedSend(tree) => Shared::into_inner(tree).map_or_else(Vec::new, tree_sub),
            #[cfg(er_unsync)]
            Self::BoxedSync(tree) => Shared::into_inner(tree).map_or_else(Vec::new, tree_sub),
        }
    }

    fn address(&self) -> usize {
        match self {
            Self::Typed(root) => Shared::as_ptr(root).cast::<()>().addr(),
            Self::Boxed(tree) => Shared::as_ptr(tree).cast::<()>().addr(),
            #[cfg(er_unsync)]
            Self::BoxedSendSync(tree) => Shared::as_ptr(tree).cast::<()>().addr(),
            #[cfg(er_unsync)]
            Self::BoxedSend(tree) => Shared::as_ptr(tree).cast::<()>().addr(),
            #[cfg(er_unsync)]
            Self::BoxedSync(tree) => Shared::as_ptr(tree).cast::<()>().addr(),
        }
    }
}

pub struct ErSharedBranch {
    root: Option<SharedRoot>,
}
impl ErSharedBranch {
    pub fn view(&self) -> Option<(&StoredError, &[ErSub])> {
        Some(self.root.as_ref()?.view())
    }

    /// Which shared tree this is, the same for every branch holding it.
    pub fn address(&self) -> Option<usize> {
        Some(self.root.as_ref()?.address())
    }
}
impl Drop for ErSharedBranch {
    fn drop(&mut self) {
        let Some(root) = self.root.take() else {
            return;
        };
        let mut pending = root.into_sub();

        // Take each shared root before its wrapper drops so a long chain uses one stack frame.
        while let Some(item) = pending.pop() {
            let ErSub::Branch(mut branch) = item else {
                continue;
            };
            append_sub(&mut pending, &mut branch.sub);

            if let ErValueStorage::Shared(shared) = &mut branch.error.storage
                && let Some(root) = shared.root.take()
            {
                append_sub(&mut pending, &mut root.into_sub());
            }
        }
    }
}

impl<E> ErTree<E> {
    /// Share the tree so you can clone it and attach it below other errors.
    #[inline]
    pub fn er_share(self) -> ErSharedTree<E> {
        ErSharedTree {
            tree: Shared::new(self),
        }
    }

    /// Whether this tree is `failure` or has that same shared tree below it.
    pub fn er_contains_shared<T: 'static>(&self, failure: &ErSharedTree<T>) -> bool
    where
        E: 'static,
    {
        let tree = Shared::as_ptr(&failure.tree);
        if TypeId::of::<E>() == TypeId::of::<T>() && ptr::addr_eq(self, tree) {
            return true;
        }

        let target = tree.cast::<()>().addr();
        ErBranches::once(&self.sub).any(|branch| branch.error.shared_address() == Some(target))
    }
}

impl<E> ErSharedTree<E> {
    /// Whether both are the same failure, not just equal looking ones.
    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        Shared::ptr_eq(&this.tree, &other.tree)
    }

    /// Save a report next to the shared tree, the tree and its other clones stay as they were.
    pub fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> ErSavedResult<Self> {
        ErSavedResult {
            value: self,
            saved: saved.er_save_into(title.into()).into_iter().collect(),
        }
    }
}
impl<E: ErShareable> ErSharedTree<E> {
    /// Build the new top from fields taken from the shared top.
    #[track_caller]
    pub fn er_with<A>(
        self,
        fields: impl ErWithFields<E, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        let error = fields(&self.tree.top).er_into_error();
        with_source(error, self)
    }

    /// Like `.er_with()`, but you get the whole shared tree in the closure to search.
    #[track_caller]
    pub fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<Self, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        let error = fields(&self).er_into_error();
        with_source(error, self)
    }
}

impl<E: ErReportError<ErBoxedInput>> ErSharedTree<E> {
    /// Returns the FIRST match.
    pub fn er_find<T: Error + 'static>(&self) -> Option<&T> {
        ErBoxedTreeExt::er_find(&*self.tree)
    }

    /// Finds all the instances of an error type.
    pub fn er_find_all<T: Error + 'static>(&self) -> ErFindAll<'_, T> {
        ErBoxedTreeExt::er_find_all(&*self.tree)
    }

    /// True if this type is anywhere in the tree or its native sources.
    pub fn er_contains<T: Error + 'static>(&self) -> bool {
        self.er_find::<T>().is_some()
    }
}

impl<E: ErReportError<Input>, Input> IntoErSnapshot<Input> for ErSharedTree<E> {
    fn into_er_snapshot(self) -> ErSnapshot {
        self.tree.er_snapshot()
    }

    fn into_er_report_text(self) -> String {
        self.tree.er_report()
    }
}
impl<E> Clone for ErSharedTree<E> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            tree: Shared::clone(&self.tree),
        }
    }
}
impl<E> PartialEq for ErSharedTree<E> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Self::ptr_eq(self, other)
    }
}
impl<E> Eq for ErSharedTree<E> {}
impl<E> Deref for ErSharedTree<E> {
    type Target = ErTree<E>;

    #[inline]
    fn deref(&self) -> &ErTree<E> {
        &self.tree
    }
}
impl<E> From<ErTree<E>> for ErSharedTree<E> {
    fn from(tree: ErTree<E>) -> Self {
        tree.er_share()
    }
}
impl<E> From<Box<ErTree<E>>> for ErSharedTree<E> {
    fn from(tree: Box<ErTree<E>>) -> Self {
        Self {
            tree: Shared::from(tree),
        }
    }
}
impl<E: ErShareable> IntoErBranch for ErSharedTree<E> {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.tree.top
    }

    fn into_er_branch(self) -> ErBranch {
        shared_branch(self.tree, |tree| SharedRoot::Typed(tree))
    }
}
impl<E: BoxedShareable> IntoErBranch<ErBoxedInput> for ErSharedTree<E> {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.tree.top
    }

    fn into_er_branch(self) -> ErBranch {
        shared_branch(self.tree, E::into_shared_root)
    }
}

fn shared_branch<E>(
    tree: Shared<ErTree<E>>,
    erase: impl FnOnce(Shared<ErTree<E>>) -> SharedRoot,
) -> ErBranch {
    ErBranch {
        src_location: tree.src_location,
        error: ErValue::from_shared(ErSharedBranch {
            root: Some(erase(tree)),
        }),
        sub: Vec::new(),
    }
}

impl<E: ErShareable> IntoErBranch for &ErSharedTree<E> {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.tree.top
    }

    fn into_er_branch(self) -> ErBranch {
        self.clone().into_er_branch()
    }
}
impl<E: ErShareable> ErErrorExt for &ErSharedTree<E> {}
impl<E: BoxedShareable> IntoErBranch<ErBoxedInput> for &ErSharedTree<E> {
    type Error = E;

    fn er_error(&self) -> &E {
        &self.tree.top
    }

    fn into_er_branch(self) -> ErBranch {
        self.clone().into_er_branch()
    }
}
impl<'a, E, Input> IntoErBranch<Input> for &'a mut ErSharedTree<E>
where
    &'a ErSharedTree<E>: IntoErBranch<Input, Error = E>,
{
    type Error = E;

    fn er_error(&self) -> &E {
        &self.tree.top
    }

    fn into_er_branch(self) -> ErBranch {
        (&*self).into_er_branch()
    }
}
impl<E: BoxedShareable> ErErrorExt<ErBoxedInput> for ErSharedTree<E> {}
impl<E: BoxedShareable> ErErrorExt<ErBoxedInput> for &ErSharedTree<E> {}
impl<E, Input> ErSharedTreeRefExt<E, Input> for &ErSharedTree<E>
where
    Self: ErInput<Input>,
{
    #[track_caller]
    fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<ErSharedTree<E>, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        with_source(fields(self).er_into_error(), self)
    }
}
impl<E: BoxedShareable> ErSharedTreeRefExt<E, ErBoxedInput> for ErSharedTree<E> {
    #[track_caller]
    fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<Self, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        with_source(fields(&self).er_into_error(), self)
    }
}
