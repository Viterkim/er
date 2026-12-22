use crate::internal::caller_location;
use crate::{ErBranch, ErContextExt, ErInput, ErIteratorExt, ErMake, ErResult, ErSub, ErTree};
use core::error::Error;

#[cold]
#[inline(never)]
#[track_caller]
fn collect_all_failed<I, T, E, A, Mode, Input>(
    source: ErBranch,
    remaining: I,
    error: impl ErMake<A, Mode>,
) -> ErTree<A>
where
    I: Iterator<Item = Result<T, E>>,
    E: ErInput<Input>,
    A: Error + 'static,
{
    let mut sub = alloc::vec![ErSub::Branch(source)];
    for error in remaining.filter_map(Result::err) {
        sub.push(ErSub::Branch(error.into_er_input()));
    }

    ErTree {
        top: error.er_make(),
        src_location: caller_location(),
        sub: sub.into(),
    }
}

#[track_caller]
fn collect_until_error<T, E: ErInput<Input>, Input, C: FromIterator<T>>(
    remaining: &mut impl Iterator<Item = Result<T, E>>,
) -> Result<C, ErBranch> {
    let here = caller_location();
    let convert = |error: E| {
        let mut branch = error.into_er_input();
        if branch.src_location.is_some_and(|loc| loc.file() == file!()) {
            branch.src_location = here;
        }
        branch
    };
    let mut failure = None;
    let values = remaining
        .by_ref()
        .map_while(|result| match result {
            Ok(value) => Some(value),
            Err(error) => {
                // Convert before returning None so collectors like BTreeMap don't drop duplicates while a guard is locked.
                failure = Some(convert(error));
                None
            }
        })
        .fuse()
        .collect();

    match failure {
        Some(branch) => {
            drop(values);
            Err(branch)
        }
        None => Ok(values),
    }
}

impl<I, T, E, Mode, Input> ErIteratorExt<Mode, Input> for I
where
    I: Iterator<Item = Result<T, E>>,
{
    type Ok = T;
    // The `ErInput` bound is on the methods, on the impl rustc only says that `&I` isn't an iterator.
    type Err = E;

    #[track_caller]
    fn er_collect_until_err<C, A>(self, error: impl ErMake<A, Mode>) -> ErResult<C, A>
    where
        C: FromIterator<T>,
        A: Error + 'static,
        E: ErInput<Input>,
    {
        let mut remaining = self.fuse();
        match collect_until_error(&mut remaining) {
            Ok(values) => {
                drop(remaining);
                drop(error);
                Ok(values)
            }
            Err(branch) => {
                drop(remaining);
                Err(branch).er(error)
            }
        }
    }

    #[track_caller]
    #[inline]
    fn er_collect_all<C, A>(self, error: impl ErMake<A, Mode>) -> ErResult<C, A>
    where
        C: FromIterator<T>,
        A: Error + 'static,
        E: ErInput<Input>,
    {
        let mut remaining = self.fuse();
        let collected = collect_until_error(&mut remaining);

        let failure = match collected {
            Ok(values) => match remaining.find_map(Result::err) {
                Some(failure) => {
                    if !E::UNLOCKS {
                        drop(values);
                    }

                    failure.into_er_input()
                }
                None => {
                    drop(error);
                    return Ok(values);
                }
            },
            Err(branch) => branch,
        };

        Err(collect_all_failed(failure, remaining, error))
    }
}
