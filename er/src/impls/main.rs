use crate::impls::saved::ErOwnedFailure;
use crate::{
    ErBranch, ErFields, ErFromFields, ErInputMut, ErMainError, ErMainFailure, ErReportError,
    ErTree, IntoErBranch, IntoErTree,
};
use core::{error::Error, fmt};

impl<E> From<ErTree<E>> for ErMainFailure<E> {
    fn from(tree: ErTree<E>) -> Self {
        Self { tree }
    }
}
impl<E: Error + 'static> From<E> for ErMainFailure<E> {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn from(error: E) -> Self {
        Self {
            tree: ErTree::from(error),
        }
    }
}
impl<E: ErReportError<()>> fmt::Debug for ErMainFailure<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.tree.internal_report(), formatter)
    }
}
impl<E> IntoErTree for ErMainFailure<E> {
    type Error = E;

    fn into_er_tree(self) -> ErTree<E> {
        self.tree
    }
}
impl<E> ErOwnedFailure for ErMainFailure<E> {
    fn tree_mut(&mut self) -> &mut ErTree<E> {
        &mut self.tree
    }
}
impl<E, Input> IntoErBranch<Input> for ErMainFailure<E>
where
    ErTree<E>: IntoErBranch<Input>,
{
    type Error = <ErTree<E> as IntoErBranch<Input>>::Error;

    fn er_error(&self) -> &Self::Error {
        self.tree.er_error()
    }

    fn into_er_branch(self) -> ErBranch {
        self.tree.into_er_branch()
    }
}
impl<E, Input> ErInputMut<Input> for ErMainFailure<E>
where
    ErTree<E>: ErInputMut<Input>,
{
    fn er_input_error_mut(&mut self) -> &mut Self::Error {
        self.tree.er_input_error_mut()
    }
}

impl fmt::Display for ErMainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MainError")
    }
}
impl fmt::Debug for ErMainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErMainError {}
impl ErFromFields<(), ErFields> for ErMainError {
    fn er_from_fields((): ()) -> Self {
        Self
    }
}
