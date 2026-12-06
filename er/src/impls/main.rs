use crate::impls::saved::ErOwnedFailure;
use crate::{
    ErBranch, ErFields, ErFromFields, ErInputMut, ErMainError, ErMainFailure, ErMainInput,
    ErMainSource, ErReportError, ErTree, IntoErBranch, IntoErTree,
};
use core::{error::Error, fmt};

impl<E, X: ErMainInput<E>> From<X> for ErMainFailure<E> {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn from(error: X) -> Self {
        Self {
            tree: error.into_main_tree(),
        }
    }
}
impl<E> ErMainSource for ErTree<E> {}
impl<E> ErMainInput<E> for ErTree<E> {
    fn into_main_tree(self) -> ErTree<E> {
        self
    }
}
impl<E: Error + 'static> ErMainSource for E {}
impl<E: Error + 'static> ErMainInput<E> for E {
    fn into_main_tree(self) -> ErTree<E> {
        ErTree::from(self)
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
