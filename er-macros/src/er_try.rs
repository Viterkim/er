use crate::{
    er_all,
    names::{binding, binding_suffix, identifiers, shield_bindings},
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::{Path, Token, parse::Parse, parse::ParseStream};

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

// Lint attributes on an item are fine, only a `#[cfg(..)]` would change the tuple.
fn cfg_attribute(result: &TokenTree) -> Option<TokenStream> {
    let (attributes, _) = er_all::split_attributes(result);
    let attributes: Vec<_> = attributes.into_iter().collect();

    attributes
        .chunks(2)
        .find(|pair| match &pair[1] {
            TokenTree::Group(body) => {
                matches!(body.stream().into_iter().next(), Some(TokenTree::Ident(name)) if name == "cfg")
            }
            _ => false,
        })
        .map(|pair| pair.iter().cloned().collect())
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
    let ok = binding(&reserved, &format!("__er_try_values_{suffix:x}"));
    let errors = binding(&reserved, &format!("__er_try_errors_{suffix:x}"));

    if er_all::short_list(results.len()) {
        let values: Vec<_> = (0..results.len())
            .map(|index| binding(&reserved, &format!("__er_value_{index}")))
            .collect();
        let shield = shield_bindings([&ok, &errors]);
        let value_shields = shield_bindings(&values);
        let items = results.iter().enumerate().map(|(index, result)| {
            er_all::short_item(&er_path, result, &errors, results.len() - index)
        });

        return quote! {{
            use #er_path::er_internal::ErWrappedFallback as _;

            #shield
            let mut #errors = ::core::option::Option::None;
            let #ok = ({
                #value_shields
                |#ok| match #ok {
                    (#(::core::option::Option::Some(#values),)*) => ::core::option::Option::Some((#(#values,)*)),
                    _ => ::core::option::Option::None,
                }
            })((#(#items,)*));

            match #ok {
                ::core::option::Option::Some(#ok) => ::core::result::Result::Ok(#ok),
                ::core::option::Option::None => ::core::result::Result::Err(
                    #er_path::er_internal::aggregate::tree_from_branches(
                        ::core::option::Option::unwrap_or_default(#errors),
                        #er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top),
                    ),
                ),
            }
        }};
    }

    let items = results.iter().map(|result| {
        let span = er_all::expression_span(result);
        quote_spanned!(span=> #er_path::er_internal::ErMacroItem(#result, ::core::marker::PhantomData).item(0))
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
