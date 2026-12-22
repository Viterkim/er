use crate::impls::branch::shared_address;
use crate::walk::{
    Addresses, ErBranches, ErEvents, MAX_SOURCE_HOPS, PendingBranches, PendingError, Seen,
    SharedExpansions,
};
use crate::{
    ErBranch, ErEntry, ErEntryKind, ErFindAll, ErLevel, ErPrintedSubs, ErSaved, ErSources,
    ErSrcLocation, ErSub, ErSubsSource, ErWalkItem, ErWalkTree,
};
use alloc::vec::Vec;
use core::{error::Error, fmt, marker::PhantomData, mem, ptr};

const MAX_SHARED_REPEATS: usize = 256;

impl SharedExpansions {
    fn omit_children(&mut self, branch: &ErBranch) -> bool {
        shared_address(branch).is_some_and(|address| self.omit(address))
    }

    fn omit(&mut self, address: usize) -> bool {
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
                let mut set = Addresses::default();
                set.insert(*first);
                set.insert(address);
                *self = Self::Many(set);
                true
            }
            Self::Many(set) => set.insert(address),
        }
    }
}

impl Addresses {
    fn insert(&mut self, address: usize) -> bool {
        if self.used * 2 >= self.slots.len() {
            let size = (self.slots.len() * 2).max(16);
            let old = mem::replace(&mut self.slots, alloc::vec![0; size]);
            self.used = 0;

            for address in old.into_iter().filter(|&address| address != 0) {
                self.insert(address);
            }
        }

        // The low bits are always 0, allocations are aligned.
        let mask = self.slots.len() - 1;
        let mut index = (address >> 4) ^ (address >> 12);
        loop {
            let slot = &mut self.slots[index & mask];
            if *slot == address {
                return false;
            }
            if *slot == 0 {
                *slot = address;
                self.used += 1;
                return true;
            }
            index += 1;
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

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next_report_row()
    }
}

impl<'a> ErEvents<'a> {
    pub fn from_level(
        error: &'a (dyn Error + 'static),
        siblings: ErLevel<'a>,
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self {
            next_error: Some(PendingError {
                error,
                checkpoint: error,
                depth: 0,
                parent: None,
                sources_left: MAX_SOURCE_HOPS,
                is_last: true,
                src_location: location,
            }),
            branches: PendingBranches {
                siblings,
                parent: 0,
                depth: 1,
            },
            pending: Vec::new(),
            shared: SharedExpansions::default(),
            next_index: 0,
        }
    }

    pub fn new(
        error: &'a (dyn Error + 'static),
        sub: &'a [ErSub],
        location: Option<ErSrcLocation>,
    ) -> Self {
        Self::from_level(error, ErLevel::new(sub), location)
    }

    /// The source we go on with, unless it's the list of a std_error Wrap. Then what's in there comes next.
    // Asked here and not next to `error.source()`, or every error without a source pays for it.
    #[inline(always)]
    fn take_next_error(&mut self) -> Option<PendingError<'a>> {
        let next = self.next_error.take()?;
        if let Some(parent) = next.parent
            && let Some(items) = wrapped_subs(next.error)
        {
            let repeated = self.open_wrapped(items, next.error, parent, next.depth);
            return repeated.then_some(PendingError {
                error: &SharedChildren,
                ..next
            });
        }

        Some(next)
    }

    /// True if these were shown too often already, an ErSharedTree<Wrap> can double the report at every level too.
    #[cold]
    fn open_wrapped(
        &mut self,
        items: &'a [ErSub],
        source: &'a (dyn Error + 'static),
        parent: usize,
        depth: usize,
    ) -> bool {
        // The text of that Wrap already has them.
        if source.is::<ErPrintedSubs>() {
            return false;
        }
        if self.shared.omit(items.as_ptr().addr()) {
            return true;
        }

        let level = &mut self.branches;
        if level.parent == parent && level.siblings.frozen.is_empty() {
            // One list with what got added next to it, so only the very last one gets the last corner.
            level.siblings.frozen = items;
            return false;
        }

        let next = PendingBranches {
            siblings: ErLevel::new(items),
            parent,
            depth,
        };
        let rest = mem::replace(level, next);
        if !rest.siblings.is_empty() {
            self.pending.push(rest);
        }

        false
    }

    fn last_sibling(&self) -> bool {
        self.pending
            .last()
            .is_none_or(|next| next.parent != self.branches.parent)
    }

    // Inlined so a report can skip the parts of ErEntry it doesn't print.
    #[inline(always)]
    pub(crate) fn next_report_row(&mut self) -> Option<ErWalkItem<'a>> {
        if self.next_error.is_none() && !self.shared.show_marker {
            let mut siblings = self.branches.siblings;
            if let Some((ErSub::Branch(branch), is_last)) = siblings.pop_front_with_last() {
                let (error, below) = branch.stored_view();
                if below.is_empty() {
                    let index = self.next_index;
                    self.next_index += 1;
                    self.branches.siblings = siblings;
                    let depth = self.branches.depth;

                    let mut src_location = branch.src_location;
                    let mut source_truncated = false;
                    if let Some(source) = error.source() {
                        if prints_report(source) {
                            src_location = None;
                        } else if same_error(source, error) {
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
                        is_last: is_last && self.last_sibling(),
                        src_location,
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
        // A source can be the list of a std_error Wrap, and that has no row of its own.
        let root = self.next_error.is_some_and(|next| next.parent.is_none());
        let known = level.frozen.len()
            + level.local.len()
            + usize::from(root)
            + usize::from(self.shared.show_marker);

        let done = known == 0 && self.next_error.is_none() && self.pending.is_empty();
        (known, done.then_some(0))
    }

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.next_index;
        let (mut entry, has_sub, hops, checkpoint) = if let Some(next) = self.take_next_error() {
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

            let (item, end) = self.branches.siblings.pop_front_with_last()?;
            let is_last = end && self.last_sibling();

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
                if !end {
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
        if let Some(error) = entry.error.source() {
            // Brent's cycle check catches a loop of any length, the hop cap is for chains that really are that deep.
            let taken = MAX_SOURCE_HOPS - hops;
            let checkpoint = if taken.is_power_of_two() {
                entry.error
            } else {
                checkpoint
            };
            if prints_report(error) {
                entry.src_location = None;
            } else if hops == 0 || same_error(error, checkpoint) {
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
            seen: Seen::default(),
            repeats_left: MAX_SHARED_REPEATS,
        }
    }

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    pub(crate) fn once(sub: &'a [ErSub]) -> Self {
        Self {
            repeats_left: 0,
            ..Self::new(sub)
        }
    }

    /// Continue with what a std_error Wrap in this error's sources has below it.
    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    pub(crate) fn open_sources(&mut self, error: &'a (dyn Error + 'static)) {
        if let Some(items) = ErSources::from_root(error).find_map(wrapped_subs) {
            self.open_wrapped(items);
        }
    }

    fn open_wrapped(&mut self, items: &'a [ErSub]) {
        // Every empty list has the same address.
        if !items.is_empty() && !self.omit(items.as_ptr().addr()) {
            self.open(ErLevel::new(items));
        }
    }

    fn omit(&mut self, address: usize) -> bool {
        if self.seen.insert(address) {
            return false;
        }

        if self.repeats_left == 0 {
            return true;
        }
        self.repeats_left -= 1;
        false
    }

    fn open(&mut self, level: ErLevel<'a>) {
        let rest = mem::replace(&mut self.branches, level);
        if !rest.is_empty() {
            self.pending.push(rest);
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
            && shared_address(branch).is_some_and(|address| self.omit(address))
        {
            below.frozen = &[];
        }
        if !below.is_empty() {
            self.open(below);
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
                repeats_left: 0,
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

            while let Some(source) = self.sources.next() {
                if let Some(items) = wrapped_subs(source) {
                    self.branches.open_wrapped(items);
                    self.sources = ErSources::new(None);
                } else if let Some(found) = source.downcast_ref::<T>() {
                    return Some(found);
                }
            }

            self.current = Some(self.branches.next_with(|_, error| error)?);
        }
    }
}

/// The list, if this `source()` came from a std_error Wrap.
// Asking for the type is a call for each one, the size is right there and rules out almost every source.
#[inline(always)]
pub fn wrapped_subs<'a>(source: &'a (dyn Error + 'static)) -> Option<&'a [ErSub]> {
    if size_of_val(source) != size_of::<ErSubsSource>() {
        return None;
    }

    subs_in(source)
}

#[cold]
#[inline(never)]
fn subs_in<'a>(source: &'a (dyn Error + 'static)) -> Option<&'a [ErSub]> {
    let list = match source.downcast_ref::<ErSubsSource>() {
        Some(source) => &source.list,
        None => source.downcast_ref::<ErPrintedSubs>()?,
    };

    Some(&list.items)
}

/// This error's text is a whole report, so a line behind it would be on the last error in there.
#[inline(always)]
pub fn prints_report(source: &(dyn Error + 'static)) -> bool {
    size_of_val(source) == size_of::<ErPrintedSubs>() && source.is::<ErPrintedSubs>()
}

// Address and vtable, a first field can share its parent's address. The hop cap catches a duplicated vtable.
pub fn same_error(a: &(dyn Error + 'static), b: &(dyn Error + 'static)) -> bool {
    ptr::eq(a, b)
}
