use crate::{
    er_all,
    names::{binding, binding_suffix, identifiers, shield_bindings},
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::parse::{Parse, ParseStream, Parser};
use syn::{Attribute, Path, Token};

pub struct Input {
    pub er_path: Path,
    pub results: Vec<TokenTree>,
    pub top: TokenTree,
}
impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let er_path = input.parse()?;
        input.parse::<Token![,]>()?;
        let content;
        syn::bracketed!(content in input);
        let results: Vec<_> = content
            .parse_terminated(TokenTree::parse, Token![,])?
            .into_iter()
            .collect();
        if let Some(cfg) = results.iter().find_map(cfg_attribute) {
            return Err(syn::Error::new_spanned(
                cfg,
                "`er_try!` hands back a tuple, so an item can't be cfg'd out. Put the `#[cfg]` on whole `er_try!` calls, or use `er_all!` if you only need the errors",
            ));
        }
        input.parse::<Token![,]>()?;
        let top = input.parse()?;

        Ok(Self {
            er_path,
            results,
            top,
        })
    }
}

fn cfg_attribute(result: &TokenTree) -> Option<Attribute> {
    let (attributes, _) = er_all::split_attributes(result);
    Attribute::parse_outer
        .parse2(attributes)
        .ok()?
        .into_iter()
        .find(|attr| attr.path().is_ident("cfg"))
}

pub fn expand(
    Input {
        er_path,
        results,
        top,
    }: Input,
) -> TokenStream {
    let tokens = quote!(#top #(#results)*);
    let suffix = binding_suffix(&tokens);
    let reserved = identifiers(tokens);
    let ok = binding(&reserved, &format!("__er_ok_{suffix:x}"));
    let errors = binding(&reserved, &format!("__er_err_{suffix:x}"));

    if er_all::short_list(results.len()) {
        let helper = format_ident!("try_values_{}", results.len());
        let shield = shield_bindings([&ok, &errors]);
        let items = results.iter().enumerate().map(|(index, result)| {
            er_all::short_item(&er_path, result, &errors, results.len() - index)
        });

        return quote! {{
            use #er_path::er_internal::ErWrappedFallback as _;

            #shield
            let mut #errors = ::core::default::Default::default();
            match #er_path::er_internal::aggregate::#helper(#(#items),*) {
                ::core::option::Option::Some(#ok) => ::core::result::Result::Ok(#ok),
                ::core::option::Option::None => ::core::result::Result::Err(
                    #er_path::er_internal::aggregate::tree_from_branches(
                        #errors,
                        #er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top),
                    ),
                ),
            }
        }};
    }

    let items = results.iter().map(|result| {
        let span = er_all::expression_span(result);

        // The match arm drops each item's temps before the next one runs, so two `borrow_mut()` don't panic.
        quote_spanned!(span=>
            match () {
                () => #er_path::er_internal::ErMacroItem(#result, ::core::marker::PhantomData).item(0),
            }
        )
    });
    let gathered = if results.len() <= 12 {
        let helper = format_ident!("try_all_{}", results.len());
        quote!(#er_path::er_internal::aggregate::#helper(#(#items),*))
    } else {
        let values: Vec<_> = (0..results.len())
            .map(|index| binding(&reserved, &format!("__er_value_{index}")))
            .collect();
        let shields = shield_bindings(&values);
        let types = values
            .iter()
            .map(|_| quote!(::core::result::Result<_, #er_path::ErBranch>));

        quote! {
            ({
                #shields
                |(#(#values,)*): (#(#types,)*)| match (#(#values,)*) {
                    (#(::core::result::Result::Ok(#values),)*) =>
                        ::core::result::Result::Ok((#(#values,)*)),
                    (#(#values,)*) => ::core::result::Result::Err(
                        #er_path::er_internal::aggregate::gather_branches(
                            &mut [#(#values.map(::core::mem::drop)),*],
                        ),
                    ),
                }
            })((#(#items,)*))
        }
    };

    quote! {{
        use #er_path::er_internal::ErWrappedFallback as _;

        match #gathered {
            ::core::result::Result::Ok(#ok) => ::core::result::Result::Ok(#ok),
            ::core::result::Result::Err(#errors) => ::core::result::Result::Err(
                #er_path::er_internal::aggregate::tree_from_branches(
                    #errors,
                    #er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top),
                ),
            ),
        }
    }}
}
