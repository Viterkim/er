use crate::impls::saved::ErSaveFailure;
use crate::{ErBranch, ErErrorExt, ErPoisonInput, ErSaveExt, ErSaveInput, ErSaved, IntoErBranch};
use alloc::string::String;
use std::sync::{MutexGuard, PoisonError, RwLockReadGuard, RwLockWriteGuard};

// std's own `PoisonError<()>` goes in the tree instead of the one holding the guard, which drops and unlocks when
// `into_er_branch` returns.
#[cfg_attr(feature = "src_locations", track_caller)]
fn poisoned() -> ErBranch {
    ErBranch::at_caller(PoisonError::new(()))
}

impl<'a, T: ?Sized> IntoErBranch<ErPoisonInput> for PoisonError<MutexGuard<'a, T>> {
    type Error = Self;

    fn er_error(&self) -> &Self {
        self
    }

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        poisoned()
    }
}
impl<'a, T: ?Sized> ErErrorExt<ErPoisonInput> for PoisonError<MutexGuard<'a, T>> {}

impl<'a, T: ?Sized> IntoErBranch<ErPoisonInput> for PoisonError<RwLockReadGuard<'a, T>> {
    type Error = Self;

    fn er_error(&self) -> &Self {
        self
    }

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        poisoned()
    }
}
impl<'a, T: ?Sized> ErErrorExt<ErPoisonInput> for PoisonError<RwLockReadGuard<'a, T>> {}

impl<'a, T: ?Sized> IntoErBranch<ErPoisonInput> for PoisonError<RwLockWriteGuard<'a, T>> {
    type Error = Self;

    fn er_error(&self) -> &Self {
        self
    }

    #[cfg_attr(feature = "src_locations", track_caller)]
    fn into_er_branch(self) -> ErBranch {
        poisoned()
    }
}
impl<'a, T: ?Sized> ErErrorExt<ErPoisonInput> for PoisonError<RwLockWriteGuard<'a, T>> {}

// The ordinary save accepts every Error, including non-Send top errors. A guard also
// matches this mode, so an unqualified raw save can't silently store the guard.
impl<E: IntoErBranch<ErPoisonInput>> ErSaveFailure<ErPoisonInput> for E {
    type Output = ErBranch;

    fn save_failure(self, save: Option<ErSaved>) -> ErBranch {
        self.into_er_branch().save_failure(save)
    }

    fn save_value(self, title: impl Into<String>, saved: impl ErSaveInput) -> ErBranch {
        self.into_er_branch().er_save(title, saved)
    }
}
impl<E: IntoErBranch<ErPoisonInput>> ErSaveExt<ErPoisonInput> for E {
    type Output = ErBranch;

    fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> ErBranch {
        self.into_er_branch().er_save(title, saved)
    }
}
