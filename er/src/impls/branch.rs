use crate::aggregate::ErAggregateItems;
#[cfg(not(er_unsync))]
use crate::impls::boxed::freeze;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
use crate::impls::shared_tree::ErSharedBranch;
use crate::impls::walk::wrapped_subs;
use crate::impls::{presentation::report::render_level, saved};
use crate::internal::caller_location;
use crate::{ErAllItem, ErSaveInput, aggregate};
use crate::{
    ErBoxError, ErBoxedInput, ErBranch, ErFindAll, ErInput, ErInputMut, ErLevel, ErSaved,
    ErSnapshot, ErSources, ErSub, ErValue, ErValueStorage, ErWalkTree, IntoErBranch,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{
    error::Error,
    fmt,
    mem::{swap, take},
    ops::Deref,
};

pub type StoredError = <ErBoxError as Deref>::Target;

#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
#[derive(Debug)]
struct DroppedShared;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
impl fmt::Display for DroppedShared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("shared error")
    }
}
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
impl Error for DroppedShared {}

#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
static DROPPED_SHARED: DroppedShared = DroppedShared;

impl ErValue {
    /// Wrap an owned boxed error.
    #[inline]
    pub fn new(error: impl Into<ErBoxError>) -> Self {
        Self {
            storage: ErValueStorage::Error(error.into()),
        }
    }

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    pub(crate) fn from_shared(shared: ErSharedBranch) -> Self {
        Self {
            storage: ErValueStorage::Shared(Box::new(shared)),
        }
    }

    /// Borrow the error, including the top error of a shared branch.
    #[inline]
    pub fn as_error(&self) -> &(dyn Error + 'static) {
        self.stored_error()
    }

    /// True when this branch holds a shared tree.
    #[inline]
    pub fn is_shared(&self) -> bool {
        match &self.storage {
            ErValueStorage::Error(_) => false,
            #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
            ErValueStorage::Shared(_) => true,
        }
    }

    #[inline]
    pub(crate) fn stored_error(&self) -> &StoredError {
        match &self.storage {
            ErValueStorage::Error(error) => &**error,
            #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
            ErValueStorage::Shared(shared) => {
                shared.view().map_or(&DROPPED_SHARED, |(error, _)| error)
            }
        }
    }

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    #[inline]
    pub(crate) fn shared_address(&self) -> Option<usize> {
        match &self.storage {
            ErValueStorage::Error(_) => None,
            ErValueStorage::Shared(shared) => shared.address(),
        }
    }
}
impl<E: Into<ErBoxError>> From<E> for ErValue {
    fn from(error: E) -> Self {
        Self::new(error)
    }
}
impl Deref for ErValue {
    type Target = StoredError;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.stored_error()
    }
}
impl fmt::Display for ErValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_error(), formatter)
    }
}
impl fmt::Debug for ErValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_error(), formatter)
    }
}

impl ErSub {
    pub fn as_saved(&self) -> Option<&ErSaved> {
        match self {
            Self::Branch(_) => None,
            Self::Saved(saved) => Some(saved),
        }
    }

    pub fn as_branch(&self) -> Option<&ErBranch> {
        match self {
            Self::Branch(branch) => Some(branch),
            Self::Saved(_) => None,
        }
    }
}

impl<'a> ErLevel<'a> {
    pub fn new(local: &'a [ErSub]) -> Self {
        Self { frozen: &[], local }
    }

    pub fn branches(self) -> impl Iterator<Item = &'a ErBranch> {
        self.frozen
            .iter()
            .chain(self.local)
            .filter_map(ErSub::as_branch)
    }

    pub fn is_empty(self) -> bool {
        self.frozen.is_empty() && self.local.is_empty()
    }

    pub(crate) fn pop_front(&mut self) -> Option<&'a ErSub> {
        let active = if self.frozen.is_empty() {
            &mut self.local
        } else {
            &mut self.frozen
        };
        let (first, rest) = active.split_first()?;
        *active = rest;
        Some(first)
    }

    #[inline]
    pub(crate) fn pop_front_with_last(&mut self) -> Option<(&'a ErSub, bool)> {
        if let Some((first, rest)) = self.frozen.split_first() {
            self.frozen = rest;
            Some((first, rest.is_empty() && self.local.is_empty()))
        } else {
            let (first, rest) = self.local.split_first()?;
            self.local = rest;
            Some((first, rest.is_empty()))
        }
    }
}

impl ErBranch {
    /// Start a branch without a source location.
    pub fn new(error: impl Into<ErBoxError>) -> Self {
        Self {
            error: ErValue::new(error),
            src_location: None,
            sub: Vec::new(),
        }
    }

    #[inline]
    #[cfg_attr(feature = "src_locations", track_caller)]
    pub(crate) fn at_caller(error: impl Into<ErBoxError>) -> Self {
        Self {
            error: ErValue::new(error),
            src_location: caller_location(),
            sub: Vec::new(),
        }
    }

    #[track_caller]
    pub fn er_add<Mode, Kind>(
        mut self,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> Self {
        aggregate::append(&mut self.sub, items);
        self
    }

    pub fn er_save(mut self, title: impl Into<String>, saved: impl ErSaveInput) -> Self {
        saved::push_save(&mut self.sub, saved.er_save_into(title.into()));
        self
    }

    /// Direct sub errors and saved reports on this branch, including the ones from a shared tree.
    #[inline]
    pub fn er_sub(&self) -> impl Iterator<Item = &ErSub> {
        let level = self.stored_view().1;
        level.frozen.iter().chain(level.local)
    }

    /// The whole report as text.
    #[must_use]
    pub fn er_report(&self) -> String {
        let (error, level) = self.stored_view();
        render_level(error, level, &[], self.src_location)
    }

    /// Save the messages and source structure.
    pub fn er_snapshot(&self) -> ErSnapshot {
        ErSnapshot::from_events(self.er_walk_tree().0)
    }

    /// Walk this branch in report order, including native sources and saved reports.
    pub fn er_walk_tree(&self) -> ErWalkTree<'_> {
        let (error, level) = self.stored_view();
        ErWalkTree::from_level(error, level, self.src_location)
    }

    #[inline]
    pub(crate) fn stored_view(&self) -> (&StoredError, ErLevel<'_>) {
        let level = ErLevel::new(&self.sub);
        match &self.error.storage {
            ErValueStorage::Error(error) => (&**error, level),
            #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
            ErValueStorage::Shared(shared) => match shared.view() {
                Some((error, frozen)) => (error, ErLevel { frozen, ..level }),
                None => (&DROPPED_SHARED, level),
            },
        }
    }

    /// This error's native `source()` chain.
    #[inline]
    pub fn er_sources(&self) -> ErSources<'_> {
        ErSources::from_root(self.error.as_error())
    }

    /// Returns the FIRST match.
    pub fn er_find<T: Error + 'static>(&self) -> Option<&T> {
        let (error, branches) = self.stored_view();

        find(error, branches)
    }

    /// Finds all the instances of an error type, for when you have duplicates.
    pub fn er_find_all<T: Error + 'static>(&self) -> ErFindAll<'_, T> {
        let (error, branches) = self.stored_view();
        ErFindAll::from_level(error, branches)
    }

    /// True if this type is in this branch, its sub errors or native sources.
    pub fn er_contains<T: Error + 'static>(&self) -> bool {
        self.er_find::<T>().is_some()
    }
}

/// Which shared tree this branch holds, if it holds one.
pub fn shared_address(branch: &ErBranch) -> Option<usize> {
    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    {
        branch.error.shared_address()
    }
    #[cfg(not(any(er_unsync, target_has_atomic = "ptr")))]
    {
        let _ = branch;
        None
    }
}

/// The first `T` in this error or below it.
pub fn find<'a, T: Error + 'static>(
    mut error: &'a (dyn Error + 'static),
    mut level: ErLevel<'a>,
) -> Option<&'a T> {
    loop {
        if let Some(found) = error.downcast_ref::<T>() {
            return Some(found);
        }

        for source in ErSources::from_root(error) {
            if let Some(found) = source.downcast_ref::<T>() {
                return Some(found);
            }
            if let Some(items) = wrapped_subs(source) {
                let found = ErFindAll::first_level(ErLevel::new(items)).next();
                if found.is_some() {
                    return found;
                }
                break;
            }
        }

        let branch = match (level.frozen, level.local) {
            ([], []) => return None,
            ([], [only]) | ([only], []) => only.as_branch()?,
            _ => {
                let mut branches = level.branches();
                let first = branches.next()?;
                if branches.next().is_some() {
                    return ErFindAll::first_level(level).next();
                }
                first
            }
        };

        (error, level) = branch.stored_view();
    }
}
impl Drop for ErBranch {
    #[inline(always)]
    fn drop(&mut self) {
        if !self.sub.is_empty() {
            drop_branches(take(&mut self.sub));
        }
    }
}

#[inline(never)]
fn drop_branches(mut pending: Vec<ErSub>) {
    while let [ErSub::Branch(only)] = pending.as_mut_slice() {
        pending = take(&mut only.sub);
    }

    while let Some(item) = pending.pop() {
        let ErSub::Branch(mut branch) = item else {
            continue;
        };
        append_sub(&mut pending, &mut branch.sub);
        drop(branch);

        while pending.last().is_some_and(|branch| {
            branch
                .as_branch()
                .is_none_or(|branch| branch.sub.is_empty())
        }) {
            pending.pop();
        }
    }
}

#[inline]
pub fn append_sub(pending: &mut Vec<ErSub>, sub: &mut Vec<ErSub>) {
    if sub.is_empty() {
        return;
    }

    if pending.is_empty() && sub.len() > pending.capacity() {
        swap(pending, sub);
    } else {
        pending.append(sub);
    }
}

impl IntoErBranch for ErBranch {
    type Error = <ErBoxError as Deref>::Target;

    fn er_error(&self) -> &Self::Error {
        self.stored_view().0
    }

    fn into_er_branch(self) -> Self {
        self
    }
}

#[diagnostic::do_not_recommend]
impl<E: IntoErBranch<Input>, Input> ErInput<Input> for E {
    const PLAIN: bool = E::PLAIN;
    const UNLOCKS: bool = E::UNLOCKS;
    type Error = E::Error;

    fn er_input_error(&self) -> &Self::Error {
        self.er_error()
    }

    #[inline]
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_input(self) -> ErBranch {
        self.into_er_branch()
    }
}

macro_rules! boxed_input {
    ($($bounds:tt)*) => {
        impl IntoErBranch<ErBoxedInput> for Box<dyn Error $($bounds)*> {
            const PLAIN: bool = true;
            type Error = Self;

            fn er_error(&self) -> &Self {
                self
            }

            #[cfg_attr(feature = "src_locations", track_caller)]
            fn into_er_branch(self) -> ErBranch {
                #[cfg(er_unsync)]
                let error: ErBoxError = self;
                #[cfg(not(er_unsync))]
                let error = freeze(&*self);

                ErBranch::at_caller(error)
            }
        }
        impl ErInputMut<ErBoxedInput> for Box<dyn Error $($bounds)*> {
            fn er_input_error_mut(&mut self) -> &mut Self {
                self
            }
        }
    };
}
#[cfg(not(er_unsync))]
boxed_input!();
#[cfg(er_unsync)]
boxed_input!(+ Send + Sync);
boxed_input!(+ Send);
boxed_input!(+ Sync);

#[diagnostic::do_not_recommend]
impl<E: Into<ErBoxError>> IntoErBranch for E {
    const PLAIN: bool = true;
    type Error = E;

    fn er_error(&self) -> &E {
        self
    }

    #[inline]
    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        ErBranch::at_caller(self)
    }
}
#[diagnostic::do_not_recommend]
impl<E: Into<ErBoxError>> ErInputMut for E {
    fn er_input_error_mut(&mut self) -> &mut E {
        self
    }
}
