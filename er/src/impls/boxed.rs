use crate::{ErBranch, ErInputMut, ErTree, IntoErBranch, IntoErTree, IntoErTreeRef};
use crate::{ErTestError, ErTestFailure};
use alloc::boxed::Box;

impl<E, Input> IntoErBranch<Input> for Box<ErTree<E>>
where
    ErTree<E>: IntoErBranch<Input>,
{
    type Error = <ErTree<E> as IntoErBranch<Input>>::Error;

    fn er_error(&self) -> &Self::Error {
        <ErTree<E> as IntoErBranch<Input>>::er_error(self)
    }

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        <ErTree<E> as IntoErBranch<Input>>::into_er_branch(*self)
    }
}
impl<E, Input> ErInputMut<Input> for Box<ErTree<E>>
where
    ErTree<E>: ErInputMut<Input>,
{
    fn er_input_error_mut(&mut self) -> &mut Self::Error {
        <ErTree<E> as ErInputMut<Input>>::er_input_error_mut(self)
    }
}

impl IntoErBranch for Box<ErTestFailure> {
    type Error = ErTestError;

    fn er_error(&self) -> &ErTestError {
        &self.tree.top
    }

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        self.tree.into_er_branch()
    }
}

impl<P: IntoErTree> IntoErTree for Box<P> {
    type Error = P::Error;

    fn into_er_tree(self) -> ErTree<Self::Error> {
        (*self).into_er_tree()
    }
}
impl<E> From<Box<ErTree<E>>> for ErTree<E> {
    fn from(tree: Box<ErTree<E>>) -> Self {
        tree.into_er_tree()
    }
}
impl<'a, P: IntoErTreeRef<'a>> IntoErTreeRef<'a> for Box<P> {
    type Error = P::Error;

    fn into_er_tree_ref(self) -> &'a ErTree<Self::Error> {
        (*self).into_er_tree_ref()
    }
}
