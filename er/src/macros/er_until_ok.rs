/// Run this, if it fails run the next one, if that fails run the next one...
/// Returns the first Ok with a snapshot of earlier failures, or every error under yours if all fail.
///
/// `let (text, failed) = er_until_ok!((), [read_file(path), read_file(backup)])?;`
/// `failed` is an `Option<ErSnapshot>` you can print with `.er_report()`, and it's `None` when the first one worked.
///
/// Accepts a list or an iterator, or a Vec (though everything in a Vec has already run).
#[macro_export]
macro_rules! er_until_ok {
    (|_| $fields:expr, $($results:tt)+) => {
        $crate::er_until_ok!($crate::er_internal::factory(|()| $fields), $($results)+)
    };
    ($top:expr, [$($result:expr),+ $(,)?] $(,)?) => {{
        $crate::__er_until_ok_results!($crate, [$($result),*], $top)
    }};
    ($top:expr, [] $(,)?) => {
        ::core::compile_error!("put at least one call in the list, like `er_until_ok!((), [read(path), read(backup)])`")
    };
    ($top:expr, $results:expr $(,)?) => {{
        // Drop the temp guards in `$results` before making the top error (which may need the same lock).
        let __er_gathered = $crate::er_internal::aggregate::gather_until_ok(
            $crate::er_internal::aggregate::ErAggregateItems::er_items($results),
        );
        match __er_gathered {
            (::core::option::Option::Some(__er_value), __er_errors)
                if <[$crate::ErSub]>::is_empty(&__er_errors) =>
            {
                ::core::result::Result::Ok((__er_value, ::core::option::Option::None))
            }
            (__er_found, __er_errors) => {
                // Drop the temp guards in `$top` before `until_ok` prints your errors (Display may need the same lock).
                let __er_tree = $crate::er_internal::aggregate::tree_from_branches(
                    __er_errors,
                    { use $crate::er_internal::aggregate::ErBatchTop as _; $crate::er_internal::ErNew($top).into_batch_top() },
                );
                $crate::er_internal::aggregate::until_ok(__er_found, __er_tree)
            }
        }
    }};
    ($top:expr, $first:expr, $($more:expr),+ $(,)?) => {
        ::core::compile_error!("use one list, like `er_until_ok!((), [read(path), read(backup)])`, and a tuple when your error has more fields, like `er_until_ok!((path, msg), [read(path), read(backup)])`")
    };
    ($results:expr $(,)?) => {
        ::core::compile_error!("use `er_until_ok!((), [read(path), read(backup)])`, put the top error's fields first")
    };
}
