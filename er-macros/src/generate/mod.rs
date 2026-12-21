pub mod construct;
pub mod replace_self;
pub mod source;
pub mod warnings;
pub mod wrap;

use crate::{
    format,
    input::Input,
    names::{binding, shield_bindings},
};
use proc_macro2::{Delimiter, Group, TokenStream};
use quote::quote;
use syn::{Data, DeriveInput, Fields, Meta};
use warnings::allows_deprecated;

pub fn expand(item: &DeriveInput) -> syn::Result<TokenStream> {
    let input = Input::parse(item)?;
    let er_path = &input.options.er_path;
    let formatter = binding(&input.names, "__er_f");
    let mut bindings = Vec::new();
    let formatting = format::implementations(&input, &formatter, &mut bindings);
    let error = source::implementation(&input, er_path, &mut bindings);
    let (constructor_impls, constructors) =
        construct::implementations(&input, true, &mut bindings)?;
    let shields = shield_bindings(&bindings);
    let warnings = warnings::warnings(&input);

    let wrap = match &input.options.wrap {
        Some(options) => wrap::expand(item, er_path, options, &input.names, &formatter),
        None => TokenStream::new(),
    };

    let mut output = impl_scope(item, [shields, formatting, error, constructor_impls]);
    output.extend(constructors);
    output.extend(warnings);
    output.extend(wrap);
    Ok(output)
}

pub fn impl_scope(item: &DeriveInput, items: impl IntoIterator<Item = TokenStream>) -> TokenStream {
    let allowed = allowed_lints(item);
    let body = Group::new(Delimiter::Brace, items.into_iter().collect());
    quote!(#allowed const _: () = #body;)
}

pub fn allowed_lints(item: &DeriveInput) -> TokenStream {
    let mut allowed = TokenStream::new();
    for attr in &item.attrs {
        // An `expect` on generated code would complain when the lint isn't in there.
        if (attr.path().is_ident("allow") || attr.path().is_ident("expect"))
            && let Meta::List(list) = &attr.meta
        {
            let lints = &list.tokens;
            allowed.extend(quote!(#[allow(#lints)]));
        }
    }

    if repeats_deprecated(item) {
        allowed.extend(quote!(#[allow(deprecated)]));
    }

    allowed
}

// The impls name your type and fields again, so a #[deprecated] on them would warn you about your own derive.
fn repeats_deprecated(item: &DeriveInput) -> bool {
    let allowed = |fields: &Fields| fields.iter().any(|field| allows_deprecated(&field.attrs));

    item.attrs
        .iter()
        .any(|attr| attr.path().is_ident("deprecated"))
        || match &item.data {
            Data::Struct(data) => allowed(&data.fields),
            Data::Enum(data) => data
                .variants
                .iter()
                .any(|variant| allows_deprecated(&variant.attrs) || allowed(&variant.fields)),
            Data::Union(_) => false,
        }
}
