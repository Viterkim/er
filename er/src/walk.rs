use crate::types::ErSrcLocation;
use crate::{ErLevel, ErSaved};
use alloc::vec::Vec;
use core::error::Error;
use core::marker::PhantomData;

/// Native source hops per root or stored branch. Doesn't limit Er tree depth.
pub const MAX_SOURCE_HOPS: usize = 256;

/// Kind of entry in the tree
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErEntryKind {
    Root,
    Branch,
    Source,
}

/// One error, whose message can span several lines. Indices are for this traversal and count
/// native sources.
#[derive(Clone, Copy, Debug)]
pub struct ErEntry<'a> {
    pub error: &'a (dyn Error + 'static),
    pub kind: ErEntryKind,
    pub index: usize,
    pub parent: Option<usize>,
    pub depth: usize,
    pub is_last: bool,
    /// Another native source exists, but the walk stopped at its limit or a loop.
    pub source_truncated: bool,
    pub src_location: Option<ErSrcLocation>,
}

/// An error or saved report yielded by [`ErWalkTree`].
#[derive(Clone, Copy)]
pub enum ErWalkItem<'a> {
    Error(ErEntry<'a>),
    Saved {
        saved: &'a ErSaved,
        parent: usize,
        depth: usize,
        is_last: bool,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct PendingError<'a> {
    pub error: &'a (dyn Error + 'static),
    /// An earlier error in this source chain, a `source()` that comes back to it loops forever.
    pub checkpoint: &'a (dyn Error + 'static),
    pub depth: usize,
    pub sources_left: usize,
    pub is_last: bool,
    pub parent: Option<usize>,
    pub src_location: Option<ErSrcLocation>,
}

#[derive(Clone)]
pub(crate) struct PendingBranches<'a> {
    pub siblings: ErLevel<'a>,
    pub parent: usize,
    pub depth: usize,
}

/// Walks the tree in report order, including native `source()` chains and saved reports.
#[derive(Clone)]
#[must_use]
pub struct ErWalkTree<'a>(pub(crate) ErEvents<'a>);

#[derive(Clone)]
pub(crate) struct ErEvents<'a> {
    pub next_error: Option<PendingError<'a>>,
    pub branches: PendingBranches<'a>,
    pub pending: Vec<PendingBranches<'a>>,
    pub shared: SharedExpansions,
    pub next_index: usize,
}

#[derive(Clone, Default)]
pub(crate) struct SharedExpansions {
    pub seen: Seen,
    pub repeats: usize,
    pub show_marker: bool,
}

#[derive(Clone, Default)]
pub(crate) enum Seen {
    #[default]
    Empty,
    One(usize),
    Many(Addresses),
}

/// A tiny hash set. A `BTreeSet` was 3 KB in every program, for the few that share a tree.
#[derive(Clone, Default)]
pub(crate) struct Addresses {
    /// 0 is a free slot.
    pub slots: Vec<usize>,
    pub used: usize,
}

/// Sub errors, in tree order. Excludes the root and native sources.
#[derive(Clone)]
#[must_use]
pub(crate) struct ErBranches<'a> {
    pub(crate) branches: ErLevel<'a>,
    pub(crate) pending: Vec<ErLevel<'a>>,
    pub(crate) seen: Seen,
    /// Remaining repeats for the whole traversal. Each repeated visit to any shared tree uses one.
    pub(crate) repeats_left: usize,
}

/// Walk a native `Error::source()` chain (capped at 256 hops or a loop).
#[derive(Clone)]
#[must_use]
pub struct ErSources<'a> {
    pub(crate) cursor: Option<&'a (dyn Error + 'static)>,
    pub(crate) checkpoint: Option<&'a (dyn Error + 'static)>,
    pub(crate) remaining: usize,
    pub(crate) follow_source: bool,
    /// Set when iteration stops at the hop limit or a source loop.
    pub truncated: bool,
}

/// Every matching stored or native source error, in tree order.
#[must_use]
pub struct ErFindAll<'a, T> {
    pub(crate) current: Option<&'a (dyn Error + 'static)>,
    pub(crate) sources: ErSources<'a>,
    pub(crate) branches: ErBranches<'a>,
    pub(crate) marker: PhantomData<fn() -> T>,
}
