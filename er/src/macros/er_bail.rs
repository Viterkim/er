/// Return this error now. Existing trees keep their sub errors and saved reports.
/// Works with the same helpers as `.er()`, or an error you already made.
/// Pass sub errors as a second argument. `er_bail!(tree, [cleanup])` appends to the tree before returning it.
#[macro_export]
macro_rules! er_bail {
    () => {
        $crate::er_bail!(())
    };
    (|_| $fields:expr $(,)?) => {{
        return ::core::result::Result::Err($crate::er_internal::ErBailValue::bail(
            (0, $crate::er_internal::ErFields), $crate::er_internal::factory(|()| $fields)(()),
        ));
    }};
    (|| $error:expr $(,)?) => {
        $crate::er_bail!($crate::er_internal::factory(|()| $error)(()))
    };
    ($error:expr $(,)?) => {{
        $crate::__er_refuse_format!($error);
        return ::core::result::Result::Err($crate::er_internal::ErBailValue::bail(
            (0, $crate::er_internal::ErReady),
            $error,
        ));
    }};
    (|_| $fields:expr, $($branches:tt)+) => {
        $crate::__er_bail_branches!($crate, ($crate::er_internal::factory(|()| $fields)), $($branches)+)
    };
    (|| $top:expr, $($branches:tt)+) => {
        $crate::__er_bail_branches!($crate, ($crate::er_internal::ready_factory(|| $top)), $($branches)+)
    };
    ($top:expr, $($branches:tt)+) => {
        $crate::__er_bail_branches!($crate, $top, $($branches)+)
    };
}
