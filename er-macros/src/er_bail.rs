use crate::{
    er_add::refuse_format,
    names::{macro_bindings, shield_bindings},
};
use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::{Path, Token, parse::ParseStream, parse::Parser};

pub fn expand(tokens: TokenStream) -> syn::Result<TokenStream> {
    let bind = macro_bindings(tokens.clone());
    let target = bind("bail_target");
    let tree = bind("bail_tree");
    let shield = shield_bindings(&[&target, &tree]);

    let parse = |input: ParseStream<'_>| {
        let path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let root: TokenTree = input.parse()?;
        input.parse::<Token![,]>()?;
        let branches: TokenStream = input.parse()?;

        refuse_format(
            &root,
            "`er_bail!` doesn't format, put the data in your error's fields. If you want to print the braces, put the text in a `const`",
        )?;

        Ok(quote! {{
            #shield
            use #path::er_internal::ErNewPass as _;

            let (#target, #tree) = #path::er_internal::ErBailBranches::prepare(
                0,
                #path::er_internal::ErNew(#root)
                    .__er_tree()
                    .__er_factory()
                    .__er_tree()
                    .__er_bail_root(),
            );

            return ::core::result::Result::Err(
                #path::er_internal::ErBailTree::finish(#path::__er_add_tree!(#tree, #branches), #target),
            );
        }})
    };

    parse.parse2(tokens)
}
