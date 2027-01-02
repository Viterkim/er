/// Run everything and return the values if all of them succeeded. If anything fails, every error attaches under yours.
///
/// `let (port, enabled) = er_all!((), [read_port(port), read_enabled(enabled)])?;`
/// A list returns a tuple (the error types can all be different); a Vec or an iterator returns a Vec.
///
/// The values stay alive until everything has run. You can add `.map(drop)` on the ones you don't want to hold on to.
#[macro_export]
macro_rules! er_all {
    (|_| $fields:expr, $($results:tt)+) => {
        $crate::er_all!($crate::er_internal::factory(|()| $fields), $($results)+)
    };
    ($top:expr, [$($result:expr),+ $(,)?] $(,)?) => {{
        $crate::__er_all_results!($crate, [$($result),*], $top)
    }};
    ($top:expr, [] $(,)?) => {
        ::core::compile_error!("put at least one call in the list, like `er_all!((), [read(), parse()])`")
    };
    ($top:expr, $results:expr $(,)?) => {{
        // End the statement here to drop the temp guards in `$results` first (`$top` and destructors may need the same lock).
        let (__er_values, __er_errors) = $crate::er_internal::aggregate::gather_values(
            $crate::er_internal::aggregate::ErAggregateItems::er_items($results),
        );
        if <[$crate::ErSub]>::is_empty(&__er_errors) {
            ::core::result::Result::Ok(__er_values)
        } else {
            ::core::mem::drop(__er_values);
            ::core::result::Result::Err(
                $crate::er_internal::aggregate::tree_from_branches(
                    __er_errors,
                    { use $crate::er_internal::aggregate::ErBatchTop as _; $crate::er_internal::ErNew($top).into_batch_top() },
                ),
            )
        }
    }};
    ($top:expr, $first:expr, $($more:expr),+ $(,)?) => {
        ::core::compile_error!("use one list, like `er_all!((), [read(), parse()])`, and a tuple when your error has more fields, like `er_all!((path, msg), [read(), parse()])`")
    };
    ($results:expr $(,)?) => {
        ::core::compile_error!("use `er_all!((), [parse()])`, put the top error's fields first")
    };
}
