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
///     JobError::er_report(job()).er(name).er_split()
/// }
/// ```
///
/// Without std you have to import `String` from `alloc` yourself.
#[macro_export]
macro_rules! er_lib_callback {
    ($(#[$meta:meta])* $vis:vis trait $name:ident;) => {
        // You can write your own message on it, you only see the first one.
        $(#[$meta])*
        #[allow(dead_code, unknown_or_malformed_diagnostic_attributes)]
        #[diagnostic::on_unimplemented(
            message = "you can't use `{Self}` as your error here",
            label = "use an `Error`, an `ErResult` or a `(YourError, String)`"
        )]
        $vis trait $name<Kind>: ::core::marker::Sized {
            /// Your user's own error
            type Err;

            /// Their error and the whole text of what went wrong
            fn into_report(self) -> (Self::Err, String);

            /// Their error, and their report if they had one
            fn into_parts(self) -> (Self::Err, ::core::option::Option<String>) {
                let (error, report) = self.into_report();
                (error, ::core::option::Option::Some(report))
            }

            /// Like `.er_report()`, for when you put your own error on top with `.er(..)`
            fn er_report<T>(
                result: ::core::result::Result<T, Self>,
            ) -> ::core::result::Result<T, String> {
                result.map_err(|error| error.into_report().1)
            }

            /// Like `.er_split()`, for when you give them their own error back
            fn er_split<T>(
                result: ::core::result::Result<T, Self>,
            ) -> ::core::result::Result<T, (Self::Err, String)> {
                result.map_err(Self::into_report)
            }
        }
        // You need `Kind` to have all of these, or you get E0119. std could make the pair an `Error` one day.
        $crate::er_lib_callback!(@plain $name<()> for E [E: ::core::error::Error + 'static] |error| {
            $crate::ErErrorPresentationExt::er_report(error)
        });
        impl<E, Pair: ::core::convert::Into<(E, String)>> $name<(E,)> for Pair {
            type Err = E;

            fn into_report(self) -> (E, String) {
                let (error, report) = ::core::convert::Into::into(self);
                (error, $crate::er_internal::report_or_name::<E>(report))
            }
        }
        // An ErResult with any error on top, the pair needs an `Error`.
        #[diagnostic::do_not_recommend]
        impl<E: $crate::er_internal::ErReportError<$crate::er_internal::ErBoxedInput>> $name<(E, ())>
            for $crate::ErTree<E>
        {
            type Err = E;

            fn into_report(self) -> (E, String) {
                self.er_split()
            }
        }
        $crate::er_lib_callback!(@plain $name<String> for String [] |text| {
            ::core::clone::Clone::clone(text)
        });
        $crate::er_lib_callback!(@plain $name<&'a str> for &'a str ['a] |text| {
            ::core::convert::From::from(*text)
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
            @plain $name<$crate::er_internal::Box<dyn ::core::error::Error $($bounds)*>> for E
            [E: ::core::ops::DerefMut<Target = dyn ::core::error::Error $($bounds)* + 'static>]
            |error| { $crate::ErErrorPresentationExt::er_report(&**error) }
        );
    };
    // Nobody made a report here, so `into_parts` has none. If you make one you get the same text twice after `.er()`.
    (@plain $name:ident<$kind:ty> for $error:ty [$($generics:tt)*] |$value:ident| $text:block) => {
        #[diagnostic::do_not_recommend]
        impl<$($generics)*> $name<$kind> for $error {
            type Err = $error;

            fn into_report(self) -> ($error, String) {
                let $value = &self;
                let report = $text;
                (self, $crate::er_internal::report_or_name::<$error>(report))
            }

            fn into_parts(self) -> ($error, ::core::option::Option<String>) {
                (self, ::core::option::Option::None)
            }
        }
    };
}
