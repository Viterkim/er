/// Add every failure below the error or tree you already have.
/// Returns the tree, or the branch you passed, even if nothing failed.
///
/// `let error = er_add!(error, [rollback(), cleanup()]);`
/// Or pass one error or Result, a collection like Vec or an iterator.
#[macro_export]
macro_rules! er_add {
    ($top:expr, [$($items:expr),* $(,)?] $(,)?) => {
        $crate::__er_add_tree!($crate::__er_add_root!($top), [$($items),*])
    };
    ($top:expr, $($items:tt)+) => {
        // The block drops any temporaries (like a lock guard) from `$top` before the items run.
        $crate::__er_add_tree!($crate::__er_add_root!({ $top }), $($items)+)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __er_add_tree {
    ($tree:expr, [] $(,)?) => {{
        $tree
    }};
    ($tree:expr, [$($result:expr),* $(,)?] $(,)?) => {{
        $crate::__er_add_results!($crate, [$($result),*], $tree)
    }};
    ($tree:expr, $text:literal $(,)?) => {{
        $crate::__er_add_results!($crate, [$text], $tree)
    }};
    ($tree:expr, $results:expr $(,)?) => {{
        $crate::er_internal::ErNew($tree).__er_add_items(
            0,
            $crate::er_internal::aggregate::ErAggregateItems::er_items($results),
        )
    }};
    ($tree:expr, $first:expr, $($more:expr),+ $(,)?) => {
        ::core::compile_error!("use a list for several causes, like `er_bail!(CheckErr, [read, cleanup])` or `er_add!(tree, [read, cleanup])`")
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __er_add_root {
    ($top:expr) => {{
        use $crate::er_internal::ErNewPass as _;

        $crate::er_internal::ErAddReady::__er_add_ready(
            $crate::er_internal::ErNew($top).__er_tree(),
        )
    }};
}
