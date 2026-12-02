use crate::impls::branch::shared_address;
use crate::walk::{
    ErBranches, ErEvents, MAX_SOURCE_HOPS, PendingBranches, PendingError, Seen, SharedExpansions,
};
use crate::{
    ErBranch, ErEntry, ErEntryKind, ErFindAll, ErLevel, ErSaved, ErSources, ErSrcLocation, ErSub,
    ErWalkItem, ErWalkTree,
};
use alloc::{collections::BTreeSet, vec::Vec};
use core::{error::Error, fmt, marker::PhantomData, mem, ptr};

const MAX_SHARED_REPEATS: usize = 256;

impl SharedExpansions {
    fn omit_children(&mut self, branch: &ErBranch) -> bool {
        let Some(address) = shared_address(branch) else {
            return false;
        };
        if self.seen.insert(address) {
            return false;
        }

        // Small shared trees read naturally in full. A diamond can double the report at every level.
        if self.repeats == MAX_SHARED_REPEATS {
            return true;
        }
        self.repeats += 1;
        false
    }
}

#[derive(Debug)]
struct SharedChildren;
impl fmt::Display for SharedChildren {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[shared children shown above]")
    }
}
impl Error for SharedChildren {}

impl Seen {
    fn insert(&mut self, address: usize) -> bool {
        match self {
            Self::Empty => {
                *self = Self::One(address);
                true
            }
            Self::One(first) => {
                if *first == address {
                    return false;
                }
                let mut set = BTreeSet::new();
                set.insert(*first);
                set.insert(address);
                *self = Self::Many(set);
                true
            }
            Self::Many(set) => set.insert(address),
        }
    }
}

impl<'a> ErWalkItem<'a> {
    pub fn as_error(&self) -> Option<ErEntry<'a>> {
        match self {
            Self::Error(entry) => Some(*entry),
            Self::Saved { .. } => None,
        }
    }

    pub fn as_saved(&self) -> Option<&'a ErSaved> {
        match self {
            Self::Error(_) => None,
            Self::Saved { saved, .. } => Some(saved),
        }
    }
}

impl<'a> ErWalkTree<'a> {
    pub fn new(
        error: &'a (dyn Error + 'static),
        sub: &'a [ErSub],
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self(ErEvents::new(error, sub, location))
    }

    pub(crate) fn from_level(
        error: &'a (dyn Error + 'static),
        level: ErLevel<'a>,
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self(ErEvents::from_level(error, level, location))
    }
}
impl<'a> Iterator for ErWalkTree<'a> {
    type Item = ErWalkItem<'a>;

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

impl<'a> ErEvents<'a> {
    pub fn below_level(siblings: ErLevel<'a>) -> Self {
        Self {
            next_error: None,
            branches: PendingBranches {
                siblings,
                parent: 0,
                depth: 1,
            },
            pending: Vec::new(),
            shared: SharedExpansions::default(),
            next_index: 0,
            sources: false,
        }
    }

    pub fn from_level(
        error: &'a (dyn Error + 'static),
        siblings: ErLevel<'a>,
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self {
            sources: true,
            next_error: Some(PendingError {
                error,
                checkpoint: error,
                depth: 0,
                parent: None,
                sources_left: MAX_SOURCE_HOPS,
                is_last: true,
                src_location: location,
            }),
            ..Self::below_level(siblings)
        }
    }

    pub fn new(
        error: &'a (dyn Error + 'static),
        sub: &'a [ErSub],
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self::from_level(error, ErLevel::new(sub), location)
    }

    /// Flat collections can freeze each leaf directly from the sibling slice.
    pub(crate) fn next_snapshot_row(&mut self) -> Option<ErWalkItem<'a>> {
        if self.next_error.is_none() && !self.shared.show_marker {
            let mut siblings = self.branches.siblings;
            if let Some(ErSub::Branch(branch)) = siblings.pop_front() {
                let (error, below) = branch.stored_view();
                if below.is_empty() {
                    let index = self.next_index;
                    self.next_index += 1;
                    self.branches.siblings = siblings;
                    let depth = self.branches.depth;

                    let mut source_truncated = false;
                    if let Some(source) = error.source() {
                        if same_error(source, error) {
                            source_truncated = true;
                        } else {
                            self.next_error = Some(PendingError {
                                error: source,
                                checkpoint: error,
                                depth: depth + 1,
                                parent: Some(index),
                                src_location: None,
                                is_last: true,
                                sources_left: MAX_SOURCE_HOPS - 1,
                            });
                        }
                    }

                    return Some(ErWalkItem::Error(ErEntry {
                        error,
                        kind: ErEntryKind::Branch,
                        index,
                        parent: Some(self.branches.parent),
                        depth,
                        is_last: siblings.is_empty(),
                        src_location: branch.src_location,
                        source_truncated,
                    }));
                }
            }
        }
        self.next()
    }
}
impl<'a> Iterator for ErEvents<'a> {
    type Item = ErWalkItem<'a>;

    fn size_hint(&self) -> (usize, Option<usize>) {
        let level = self.branches.siblings;
        let known = level.frozen.len()
            + level.local.len()
            + usize::from(self.next_error.is_some())
            + usize::from(self.shared.show_marker);
        (known, (known == 0 && self.pending.is_empty()).then_some(0))
    }

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.next_index;
        let (mut entry, has_sub, hops, checkpoint) = if let Some(next) = self.next_error.take() {
            let root = next.parent.is_none();
            let entry = ErEntry {
                error: next.error,
                kind: if root {
                    ErEntryKind::Root
                } else {
                    ErEntryKind::Source
                },
                index,
                parent: next.parent,
                depth: next.depth,
                is_last: next.is_last,
                source_truncated: false,
                src_location: next.src_location,
            };
            (
                entry,
                root && !self.branches.siblings.is_empty(),
                next.sources_left,
                next.checkpoint,
            )
        } else {
            if mem::take(&mut self.shared.show_marker) {
                self.next_index += 1;
                return Some(ErWalkItem::Error(ErEntry {
                    error: &SharedChildren,
                    kind: ErEntryKind::Branch,
                    index,
                    parent: Some(self.branches.parent),
                    depth: self.branches.depth,
                    is_last: self.branches.siblings.is_empty(),
                    source_truncated: false,
                    src_location: None,
                }));
            }
            if self.branches.siblings.is_empty() {
                self.branches = self.pending.pop()?;
            }

            let (item, is_last) = self.branches.siblings.pop_front_with_last()?;

            let parent = self.branches.parent;
            let depth = self.branches.depth;
            let branch = match item {
                ErSub::Saved(saved) => {
                    return Some(ErWalkItem::Saved {
                        saved,
                        parent,
                        depth,
                        is_last,
                    });
                }
                ErSub::Branch(branch) => branch,
            };

            let (error, mut below) = branch.stored_view();
            if !below.frozen.is_empty() && self.shared.omit_children(branch) {
                below.frozen = &[];
                self.shared.show_marker = true;
            }
            let has_sub = self.shared.show_marker || !below.is_empty();
            if has_sub {
                let next = PendingBranches {
                    siblings: below,
                    parent: index,
                    depth: depth + 1,
                };
                let rest = mem::replace(&mut self.branches, next);
                if !is_last {
                    self.pending.push(rest);
                }
            }
            let entry = ErEntry {
                error,
                kind: ErEntryKind::Branch,
                index,
                parent: Some(parent),
                depth,
                is_last,
                source_truncated: false,
                src_location: branch.src_location,
            };
            let start: &(dyn Error + 'static) = error;
            (entry, has_sub, MAX_SOURCE_HOPS, start)
        };

        self.next_index += 1;
        if self.sources
            && let Some(error) = entry.error.source()
        {
            // Brent's cycle check: the checkpoint moves forward after 1, 2, 4, 8.. hops, so a loop of any length
            // comes back to it within about twice its length. The hop cap stays for a chain that's just that deep.
            let taken = MAX_SOURCE_HOPS - hops;
            let checkpoint = if taken.is_power_of_two() {
                entry.error
            } else {
                checkpoint
            };
            if hops == 0 || same_error(error, checkpoint) {
                entry.source_truncated = true;
            } else {
                self.next_error = Some(PendingError {
                    error,
                    checkpoint,
                    parent: Some(index),
                    depth: entry.depth + 1,
                    sources_left: hops - 1,
                    is_last: !has_sub,
                    src_location: None,
                });
            }
        }

        Some(ErWalkItem::Error(entry))
    }
}

impl<'a> ErBranches<'a> {
    pub(crate) fn new(sub: &'a [ErSub]) -> Self {
        Self::from_level(ErLevel::new(sub))
    }

    pub(crate) fn from_level(branches: ErLevel<'a>) -> Self {
        Self {
            branches,
            pending: Vec::new(),
            seen: None,
        }
    }

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    pub(crate) fn once(sub: &'a [ErSub]) -> Self {
        Self {
            seen: Some(Seen::Empty),
            ..Self::new(sub)
        }
    }

    fn next_with<T>(
        &mut self,
        select: impl FnOnce(&'a ErBranch, &'a (dyn Error + 'static)) -> T,
    ) -> Option<T> {
        let branch = loop {
            match self.branches.pop_front() {
                Some(ErSub::Branch(branch)) => break branch,
                Some(ErSub::Saved(_)) => continue,
                None => self.branches = self.pending.pop()?,
            }
        };

        let (error, mut below) = branch.stored_view();
        if !below.frozen.is_empty()
            && let Some(seen) = &mut self.seen
            && shared_address(branch).is_some_and(|address| !seen.insert(address))
        {
            below.frozen = &[];
        }
        if !below.is_empty() {
            let rest = mem::replace(&mut self.branches, below);
            if !rest.is_empty() {
                self.pending.push(rest);
            }
        }

        Some(select(branch, error))
    }
}
impl<'a> Iterator for ErBranches<'a> {
    type Item = &'a ErBranch;

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.branches.branches().count(), None)
    }

    fn next(&mut self) -> Option<Self::Item> {
        self.next_with(|branch, _| branch)
    }
}
impl<'a> ErSources<'a> {
    /// Follow the native source chain, starting here.
    pub const fn new(next: Option<&'a (dyn Error + 'static)>) -> Self {
        Self {
            cursor: next,
            checkpoint: None,
            remaining: MAX_SOURCE_HOPS,
            follow_source: false,
            truncated: false,
        }
    }

    pub(crate) fn from_root(root: &'a (dyn Error + 'static)) -> Self {
        Self {
            cursor: Some(root),
            checkpoint: Some(root),
            remaining: MAX_SOURCE_HOPS,
            follow_source: true,
            truncated: false,
        }
    }
}
impl<'a> Iterator for ErSources<'a> {
    type Item = &'a (dyn Error + 'static);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let cursor = self.cursor.take()?;
        let error = if self.follow_source {
            cursor.source()?
        } else {
            cursor
        };
        if self.remaining == 0
            || self
                .checkpoint
                .is_some_and(|checkpoint| same_error(error, checkpoint))
        {
            self.truncated = true;
            return None;
        }

        let step = MAX_SOURCE_HOPS - self.remaining + 1;
        if self.checkpoint.is_none() || step.is_power_of_two() {
            self.checkpoint = Some(error);
        }
        self.remaining -= 1;
        self.cursor = Some(error);
        self.follow_source = true;
        Some(error)
    }
}

impl<'a, T> ErFindAll<'a, T> {
    /// Find this type in the root and below, including native sources.
    pub fn new(error: &'a (dyn Error + 'static), branches: &'a [ErSub]) -> Self {
        Self::from_level(error, ErLevel::new(branches))
    }

    pub(crate) fn from_level(error: &'a (dyn Error + 'static), level: ErLevel<'a>) -> Self {
        Self {
            current: Some(error),
            sources: ErSources::new(None),
            branches: ErBranches::from_level(level),
            marker: PhantomData,
        }
    }

    pub(crate) fn first_level(level: ErLevel<'a>) -> Self {
        Self {
            branches: ErBranches {
                seen: Some(Seen::Empty),
                ..ErBranches::from_level(level)
            },
            ..Self::below(&[])
        }
    }

    /// Find this type in these branches and below.
    pub fn below(branches: &'a [ErSub]) -> Self {
        Self {
            current: None,
            sources: ErSources::new(None),
            branches: ErBranches::new(branches),
            marker: PhantomData,
        }
    }
}
impl<'a, T: Error + 'static> Iterator for ErFindAll<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(error) = self.current.take() {
                self.sources = ErSources::from_root(error);
                if let Some(found) = error.downcast_ref::<T>() {
                    return Some(found);
                }
            }

            if let Some(found) = self.sources.find_map(<dyn Error>::downcast_ref::<T>) {
                return Some(found);
            }

            self.current = Some(self.branches.next_with(|_, error| error)?);
        }
    }
}

// The address alone isn't enough, an error's first field can be its source and share its address. Comparing the
// vtable too can miss a loop when rustc duplicates a vtable, the hop cap still ends that one.
pub fn same_error(a: &(dyn Error + 'static), b: &(dyn Error + 'static)) -> bool {
    ptr::eq(a, b)
}
