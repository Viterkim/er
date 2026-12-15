use crate::impls::saved::{ErOwnedFailure, ReportText, append_saved_slices};
use crate::{
    ErBranch, ErFields, ErFromFields, ErInputMut, ErMainError, ErMainFailure, ErMainInput,
    ErMainSource, ErReportError, ErSub, ErTree, IntoErBranch, IntoErSnapshot, IntoErTree,
    IntoErTreeRef,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{error::Error, fmt, slice};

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
impl<E> ErMainSource for Box<ErTree<E>> {}
impl<E> ErMainInput<E> for Box<ErTree<E>> {
    fn into_main_tree(self) -> ErTree<E> {
        *self
    }
}
impl<E: Error + 'static> ErMainSource for E {}
impl<E: Error + 'static> ErMainInput<E> for E {
    fn into_main_tree(self) -> ErTree<E> {
        ErTree::from(self)
    }
}
impl<E: Error + 'static> From<(E, String)> for ErMainFailure {
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn from(pair: (E, String)) -> Self {
        Self {
            tree: ErTree::new(ErMainError, ReportText(pair.into_er_report_text())),
        }
    }
}
impl fmt::Display for ReportText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl Error for ReportText {}
impl<E: ErReportError<()>> fmt::Debug for ErMainFailure<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let saved: Vec<_>;
        let mut report = self.tree.internal_report();

        if report.top.is::<ErMainError>()
            && let [ErSub::Branch(only), rest @ ..] = report.sub
            && rest.iter().all(|item| item.as_saved().is_some())
        {
            saved = rest
                .iter()
                .filter_map(ErSub::as_saved)
                .map(slice::from_ref)
                .collect();

            if let Some(text) = only.error.downcast_ref::<ReportText>() {
                return formatter.write_str(&append_saved_slices(text.0.clone(), &saved));
            }

            let (error, below) = only.stored_view();
            if below.frozen.is_empty() || below.local.is_empty() {
                report.top = error;
                report.sub = if below.local.is_empty() {
                    below.frozen
                } else {
                    below.local
                };
                report.src_location = only.src_location.or(report.src_location);
                report.extra = &saved;
            }
        }

        fmt::Display::fmt(&report, formatter)
    }
}
impl<E> IntoErTree for ErMainFailure<E> {
    type Error = E;

    fn into_er_tree(self) -> ErTree<E> {
        self.tree
    }
}
impl<'a, E> IntoErTreeRef<'a> for &'a ErMainFailure<E> {
    type Error = E;

    fn into_er_tree_ref(self) -> &'a ErTree<E> {
        &self.tree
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
