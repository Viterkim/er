/// Return this error now. Existing trees keep their sub errors and saved reports.
/// Pass the fields directly (even owned values, no `|_|` needed), or an error you already made.
/// Pass sub errors as a second argument. `er_bail!(tree, [cleanup])` appends to the tree before returning it.
///
/// This always bails. Use [`er_all!`](crate::er_all) when an empty Vec means success.
#[macro_export]
macro_rules! er_bail {
    () => {
        $crate::er_bail!(())
    };
    (|_| $fields:expr $(,)?) => {{
        return ::core::result::Result::Err($crate::er_internal::ErBailFields::er_bail_fields(
            $crate::er_internal::factory(|()| $fields)(()),
        ));
    }};
    (|| $error:expr $(,)?) => {
        $crate::er_bail!($crate::er_internal::factory(|()| $error)(()))
    };
    ($error:expr $(,)?) => {{
        $crate::__er_refuse_format!($error);
        return ::core::result::Result::Err($crate::er_internal::ErBailValue::bail(0, $error));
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
