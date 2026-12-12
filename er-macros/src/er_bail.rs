use crate::names::{binding, identifiers, shield_bindings};
use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::{LitStr, Path, Token, parse::ParseStream, parse::Parser};

pub fn expand(tokens: TokenStream) -> syn::Result<TokenStream> {
    let reserved = identifiers(tokens.clone());
    let target = binding(&reserved, "__er_bail_target");
    let tree = binding(&reserved, "__er_bail_tree");
    let shield = shield_bindings([&target, &tree]);

    let parse = |input: ParseStream<'_>| {
        let path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let root: TokenTree = input.parse()?;
        input.parse::<Token![,]>()?;
        let branches: TokenStream = input.parse()?;

        if let Ok(text) = syn::parse2::<LitStr>(root.clone().into())
            && has_placeholder(&text.value())
        {
            return Err(syn::Error::new(
                text.span(),
                "`er_bail!` doesn't format, put the data in your error's fields",
            ));
        }

        Ok(quote! {{
            #shield
            use #path::er_internal::ErNewPass as _;

            let #tree = #path::er_internal::ErNew(#root)
                .__er_tree()
                .__er_factory()
                .__er_tree()
                .__er_bail_root();
            let (#target, #tree) = #path::er_internal::ErBailBranches::prepare(0, #tree);

            return ::core::result::Result::Err(
                #path::er_internal::ErBailTree::finish(#path::__er_add_tree!(#tree, #branches), #target),
            );
        }})
    };

    parse.parse2(tokens)
}

fn has_placeholder(text: &str) -> bool {
    text.replace("{{", "").split('{').skip(1).any(|rest| {
        rest.split_once('}').is_some_and(|(inside, _)| {
            let name = inside.split(':').next().unwrap_or_default();
            name.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    })
}
