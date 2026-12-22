pub mod construct;
pub mod replace_self;
pub mod source;
pub mod warnings;
pub mod wrap;

use crate::{format, input::Input, names::binding};
use proc_macro2::{Delimiter, Group, TokenStream};
use quote::quote;
use syn::{Data, DeriveInput, Fields, Meta};
use warnings::allows;

pub fn expand(item: &DeriveInput) -> syn::Result<TokenStream> {
    let input = Input::parse(item)?;
    let er_path = &input.options.er_path;
    let formatter = binding(&input.names, "__er_f");
    let formatting = format::implementations(&input, &formatter);
    let error = source::implementation(&input, er_path);
    let constructors = construct::implementations(&input, true)?;
    let warnings = warnings::warnings(&input);

    let wrap = match &input.options.wrap {
        Some(options) => wrap::expand(item, er_path, options, &input.names, &formatter),
        None => TokenStream::new(),
    };

    let mut output = with_lints(item, [formatting, error, constructors]);
    output.extend(warnings);
    output.extend(wrap);
    Ok(output)
}

pub fn with_lints(item: &DeriveInput, items: impl IntoIterator<Item = TokenStream>) -> TokenStream {
    if allowed_lints(item).is_empty() {
        items.into_iter().collect()
    } else {
        impl_scope(item, items)
    }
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

    // The impls name your type and fields again, so a #[deprecated] on them would warn you about your own derive.
    let deprecated = item
        .attrs
        .iter()
        .any(|attr| attr.path().is_ident("deprecated"));
    if deprecated || inside_allows(item, "deprecated") {
        allowed.extend(quote!(#[allow(deprecated)]));
    } else if inside_allows(item, "warnings") {
        allowed.extend(quote!(#[allow(warnings)]));
    }

    allowed
}

fn inside_allows(item: &DeriveInput, lint: &str) -> bool {
    let fields_allow = |fields: &Fields| fields.iter().any(|field| allows(&field.attrs, lint));

    match &item.data {
        Data::Struct(data) => fields_allow(&data.fields),
        Data::Enum(data) => data
            .variants
            .iter()
            .any(|variant| allows(&variant.attrs, lint) || fields_allow(&variant.fields)),
        Data::Union(_) => false,
    }
}
