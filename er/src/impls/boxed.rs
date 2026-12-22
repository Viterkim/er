#[cfg(not(er_unsync))]
use crate::{ErBoxError, ErPrintedSubs, ErSources, ErSub, ErSubsSource};
use crate::{ErBranch, ErInputMut, ErTree, ErTreeInput, ErTreeSource, IntoErBranch, IntoErTree};
use crate::{ErTestError, ErTestFailure};
use alloc::boxed::Box;
use alloc::string::String;
#[cfg(not(er_unsync))]
use alloc::{string::ToString, vec::Vec};
use core::error::Error;
#[cfg(not(er_unsync))]
use core::fmt;

#[cfg(not(er_unsync))]
#[derive(Debug)]
struct FrozenError {
    message: String,
    source: Option<Box<Self>>,
    /// Set when the message is a whole report already.
    printed: Option<ErPrintedSubs>,
}
#[cfg(not(er_unsync))]
impl FrozenError {
    fn new(error: &dyn fmt::Display) -> Self {
        let mut message = String::new();
        if fmt::write(&mut message, format_args!("{error}")).is_err() {
            message.push_str("ER_FMT_FAILED");
        }

        Self {
            message,
            source: None,
            printed: None,
        }
    }
}
#[cfg(not(er_unsync))]
impl fmt::Display for FrozenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}
#[cfg(not(er_unsync))]
impl Error for FrozenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        if let Some(printed) = &self.printed {
            return Some(printed);
        }

        self.source.as_deref().map(|error| error as &dyn Error)
    }
}

#[cfg(not(er_unsync))]
pub(super) fn freeze(error: &(dyn Error + 'static)) -> ErBoxError {
    let mut frozen = Box::new(FrozenError::new(&error));
    let mut tail = &mut frozen;

    let mut sources = ErSources::from_root(error);
    for source in &mut sources {
        if source.is::<ErPrintedSubs>() {
            tail.printed = Some(ErPrintedSubs { items: Vec::new() });
            break;
        }
        // The text of the list is for other loggers, it leaves out what's in a saved report.
        if let Some(wrapped) = source.downcast_ref::<ErSubsSource>() {
            let reports = wrapped.list.items.iter().map(|item| match item {
                ErSub::Branch(branch) => branch.er_report(),
                ErSub::Saved(saved) => saved.to_string(),
            });
            let reports = reports.collect::<Vec<_>>().join("\n");
            tail.source = Some(Box::new(FrozenError::new(&reports)));
            break;
        }

        tail = tail.source.insert(Box::new(FrozenError::new(&source)));
    }

    if sources.truncated {
        tail.message.push_str(" [source cut short]");
    }

    frozen
}

impl<E: Error + 'static> From<E> for Box<ErTree<E>> {
    #[track_caller]
    fn from(error: E) -> Self {
        Self::new(ErTree::from(error))
    }
}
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
impl<E> ErTreeSource for Box<ErTree<E>> {}
#[diagnostic::do_not_recommend]
impl<E> ErTreeInput<E> for Box<ErTree<E>> {
    fn into_tree_input(self) -> ErTree<E> {
        self.into_er_tree()
    }
}
impl<E: Error + 'static> From<Box<ErTree<E>>> for (E, String) {
    fn from(tree: Box<ErTree<E>>) -> Self {
        tree.er_split()
    }
}
