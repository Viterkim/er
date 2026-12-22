/// Run this, if it fails run the next one, if that fails run the next one...
/// You get the first Ok and what failed before it, or every error under yours if nothing works.
///
/// `let (text, failed) = er_until_ok!((), [read_file(path), read_file(backup)])?;`
/// `failed` is an `Option<ErSnapshot>` you can print with `.er_report()`, and it's `None` when the first one worked.
///
/// Takes a list or an iterator, or a Vec (but then everything in it has already run).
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
        // The let gives back a lock from `$results` first, making your error might need it.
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
                // `failed` prints your errors right here, and that might need a lock `$top` still has.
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
