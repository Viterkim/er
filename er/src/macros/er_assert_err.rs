/// Return the error, or fail the test on Ok.
/// With a pattern, assert the error matches and return `()`.
///
/// `er_assert_err!(load(path), LoadErr::TooLarge { size } if *size > 10);`
#[macro_export]
macro_rules! er_assert_err {
    ($result:expr $(,)?) => {{
        $crate::er_internal::impls::testing::expect_error($result)?
    }};
    ($result:expr, $pattern:pat $(if $guard:expr)? $(,)?) => {{
        $crate::__er_assert_err!($crate, $result, $pattern $(if $guard)?)
    }};
}
