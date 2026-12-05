use crate::impls::saved::ErSaveFailure;
use crate::{
    ErBranch, ErErrorExt, ErInputMut, ErPoisonInput, ErSaveExt, ErSaveInput, ErSaved, IntoErBranch,
};
use alloc::string::String;
use std::sync::{
    MutexGuard, PoisonError, RwLockReadGuard, RwLockWriteGuard, TryLockError, WaitTimeoutResult,
};

fn poisoned<G>(_: PoisonError<G>) -> PoisonError<()> {
    PoisonError::new(())
}

fn try_lock<G>(error: TryLockError<G>) -> TryLockError<()> {
    match error {
        TryLockError::Poisoned(_) => TryLockError::Poisoned(PoisonError::new(())),
        TryLockError::WouldBlock => TryLockError::WouldBlock,
    }
}

macro_rules! guard_error {
    ($error:ty, $unlock:ident) => {
        impl<'a, T: ?Sized> IntoErBranch<ErPoisonInput> for $error {
            // The closure in `.er(..)` might take the same lock.
            const UNLOCKS: bool = true;
            type Error = Self;

            fn er_error(&self) -> &Self {
                self
            }

            #[cfg_attr(feature = "src_locations", track_caller)]
            fn into_er_branch(self) -> ErBranch {
                ErBranch::at_caller($unlock(self))
            }
        }
        impl<'a, T: ?Sized> ErErrorExt<ErPoisonInput> for $error {}
        impl<'a, T: ?Sized> ErInputMut<ErPoisonInput> for $error {
            fn er_input_error_mut(&mut self) -> &mut Self {
                self
            }
        }
    };
}
guard_error!(PoisonError<MutexGuard<'a, T>>, poisoned);
guard_error!(PoisonError<RwLockReadGuard<'a, T>>, poisoned);
guard_error!(PoisonError<RwLockWriteGuard<'a, T>>, poisoned);
guard_error!(
    PoisonError<(MutexGuard<'a, T>, WaitTimeoutResult)>,
    poisoned
);
guard_error!(TryLockError<MutexGuard<'a, T>>, try_lock);
guard_error!(TryLockError<RwLockReadGuard<'a, T>>, try_lock);
guard_error!(TryLockError<RwLockWriteGuard<'a, T>>, try_lock);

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
