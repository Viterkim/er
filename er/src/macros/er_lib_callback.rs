/// For when your library runs your user's function, without er in your public functions.
/// Works with `Error`, `anyhow::Error`, `Box<dyn Error>`, `ErResult`, `(MyError, String)` and `String`.
///
/// ```rust,ignore
/// er_lib_callback! { pub trait JobError; }
///
/// #[derive(Er)]
/// pub struct RunError {
///     pub name: String,
/// }
///
/// #[track_caller]
/// pub fn run_job<T, E: JobError<Kind>, Kind>(
///     name: &str,
///     job: impl FnOnce() -> Result<T, E>,
/// ) -> Result<T, (RunError, String)> {
///     JobError::user_report(job()).er(name).er_split()
/// }
/// ```
#[macro_export]
macro_rules! er_lib_callback {
    ($(#[$meta:meta])* $vis:vis trait $name:ident;) => {
        // rustc uses the first `on_unimplemented` message, so put the user's attributes first.
        $(#[$meta])*
        #[allow(dead_code, unknown_or_malformed_diagnostic_attributes)]
        #[diagnostic::on_unimplemented(
            message = "you can't use `{Self}` as your error here",
            label = "use an `Error`, an `ErResult` or a `(YourError, String)`"
        )]
        // `use yourlib::*` puts these on every error in their app too. With plain names like `into_parts`
        // a `Box` of their error runs yours and not their own, and `.er_report()` says it's not a method.
        $vis trait $name<Kind>: ::core::marker::Sized {
            /// Your user's own error
            type Err;

            /// Their error and the whole text of what went wrong
            fn into_user_report(self) -> (Self::Err, $crate::er_internal::String);

            /// Their error, and their report if they had one
            fn into_user_parts(self) -> (Self::Err, ::core::option::Option<$crate::er_internal::String>) {
                let (er_error, er_text) = self.into_user_report();
                (er_error, ::core::option::Option::Some(er_text))
            }

            /// Like `.er_report()`, for when you put your own error on top with `.er(..)`
            fn user_report<T>(
                er_result: ::core::result::Result<T, Self>,
            ) -> ::core::result::Result<T, $crate::er_internal::String> {
                er_result.map_err(|er_error| er_error.into_user_report().1)
            }

            /// Like `.er_split()`, for when you give them their own error back
            fn user_split<T>(
                er_result: ::core::result::Result<T, Self>,
            ) -> ::core::result::Result<T, (Self::Err, $crate::er_internal::String)> {
                er_result.map_err(Self::into_user_report)
            }
        }
        // You need `Kind` to have all of these, or you get E0119. std could make the pair an `Error` one day.
        $crate::er_lib_callback!(@plain $name<()> for __ErTheir [__ErTheir: ::core::error::Error + 'static] |er_error| {
            $crate::ErErrorPresentationExt::er_report(er_error)
        });
        impl<__ErTheir, __ErPair: ::core::convert::Into<(__ErTheir, $crate::er_internal::String)>> $name<(__ErTheir,)> for __ErPair {
            type Err = __ErTheir;

            fn into_user_report(self) -> (__ErTheir, $crate::er_internal::String) {
                let (er_error, er_text) = ::core::convert::Into::into(self);
                (er_error, $crate::er_internal::report_or_name::<__ErTheir>(er_text))
            }
        }
        // An ErResult with any error on top, the pair needs an `Error`.
        #[diagnostic::do_not_recommend]
        impl<__ErTheir: $crate::er_internal::ErReportError<$crate::er_internal::ErBoxedInput>> $name<(__ErTheir, ())>
            for $crate::ErTree<__ErTheir>
        {
            type Err = __ErTheir;

            fn into_user_report(self) -> (__ErTheir, $crate::er_internal::String) {
                self.er_split()
            }
        }
        // Return the shared tree, we can't move the top error out (other clones may still use it).
        $crate::__er_if_shared! {
            #[diagnostic::do_not_recommend]
            impl<__ErTheir: $crate::er_internal::ErReportError<__ErInput>, __ErInput> $name<(__ErTheir, __ErInput)>
                for $crate::ErSharedTree<__ErTheir>
            {
                type Err = Self;

                fn into_user_report(self) -> (Self, $crate::er_internal::String) {
                    let er_text = $crate::IntoErSnapshot::into_er_report_text(::core::clone::Clone::clone(&self));
                    (self, er_text)
                }
            }
        }
        $crate::er_lib_callback!(@plain $name<$crate::er_internal::String> for $crate::er_internal::String [] |er_text| {
            ::core::clone::Clone::clone(er_text)
        });
        $crate::er_lib_callback!(@plain $name<&'a ::core::primitive::str> for &'a ::core::primitive::str ['a] |er_text| {
            ::core::convert::From::from(*er_text)
        });
        // `Box<dyn Error>` and `anyhow::Error` aren't an `Error`.
        // Not `Deref`, `Arc<dyn Error>` is an `Error` already and you'd get E0283.
        $crate::er_lib_callback!(@boxed $name);
        $crate::er_lib_callback!(@boxed $name + ::core::marker::Send);
        $crate::er_lib_callback!(@boxed $name + ::core::marker::Sync);
        $crate::er_lib_callback!(@boxed $name + ::core::marker::Send + ::core::marker::Sync);
    };
    (@boxed $name:ident $($bounds:tt)*) => {
        $crate::er_lib_callback!(
            @plain $name<$crate::er_internal::Box<dyn ::core::error::Error $($bounds)*>> for __ErTheir
            [__ErTheir: ::core::ops::DerefMut<Target = dyn ::core::error::Error $($bounds)* + 'static>]
            |er_error| { $crate::ErErrorPresentationExt::er_report(&**er_error) }
        );
    };
    // Plain errors have no saved report. Generating one in `into_user_parts` would duplicate the message after `.er()`.
    (@plain $name:ident<$kind:ty> for $error:ty [$($generics:tt)*] |$value:ident| $text:block) => {
        #[diagnostic::do_not_recommend]
        impl<$($generics)*> $name<$kind> for $error {
            type Err = $error;

            fn into_user_report(self) -> ($error, $crate::er_internal::String) {
                let $value = &self;
                let er_text = $text;
                (self, $crate::er_internal::report_or_name::<$error>(er_text))
            }

            fn into_user_parts(self) -> ($error, ::core::option::Option<$crate::er_internal::String>) {
                (self, ::core::option::Option::None)
            }
        }
    };
}
