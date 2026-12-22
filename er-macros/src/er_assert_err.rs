use crate::names::{macro_bindings, shield_bindings};
use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::{Path, Token, parse::ParseStream, parse::Parser};

pub fn expand(tokens: TokenStream) -> syn::Result<TokenStream> {
    let bind = macro_bindings(tokens.clone());
    let error = bind("assert_error");
    let shield = shield_bindings(&[&error]);

    let parse = |input: ParseStream<'_>| {
        let path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let result: TokenTree = input.parse()?;
        input.parse::<Token![,]>()?;
        let pattern: TokenStream = input.parse()?;

        Ok(quote! {{
            #shield
            use #path::er_internal::ErNewPass as _;

            let #error = #path::er_internal::impls::testing::expect_error(#result)?;
            let #error = #path::er_internal::ErNew(#error).__er_tree();

            if !::core::matches!(
                #path::er_internal::ErAssertInput::top(&#error.0, 0, #error.__er_assert_top()),
                #pattern
            ) {
                return ::core::result::Result::Err(::core::convert::From::from(
                    #path::er_internal::ErAssertInput::wrong(#error.0, 0, ::core::stringify!(#pattern)),
                ));
            }
        }})
    };

    parse.parse2(tokens)
}
