pub mod body;

use crate::generate::{construct, warnings::warnings, with_lints};
use crate::input::{
    Input,
    bounds::format_generics,
    format::{FormatBody, Output},
};
use crate::names::binding;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, Ident, Result};

pub fn expand(item: &DeriveInput) -> Result<TokenStream> {
    let input = Input::parse(item)?;
    for field in input.cases.iter().flat_map(|case| &case.fields) {
        if field.options.source.is_some() {
            return Err(Error::new_spanned(
                field.item,
                "`source` needs `#[derive(Er)]`, an `ErFormat` type isn't an error, so it has no source",
            ));
        }
    }
    if input.options.wrap.is_some() {
        return Err(Error::new_spanned(
            &item.ident,
            "`wrap` needs `#[derive(Er)]`, `ErFormat` can't make a Wrap",
        ));
    }

    let formatter = binding(&input.names, "__er_f");
    let formatting = implementations(&input, &formatter);

    let needs_fields = input.cases.iter().any(|case| {
        case.default_variant
            || case
                .fields
                .iter()
                .any(|field| field.options.default.is_some() || field.options.src_location)
    });
    let constructors = construct::implementations(&input, needs_fields)?;
    let warnings = warnings(&input);

    let mut output = with_lints(item, [formatting, constructors]);
    output.extend(warnings);
    Ok(output)
}

pub fn implementations(input: &Input<'_>, formatter: &Ident) -> TokenStream {
    let name = &input.item.ident;
    let display_uses_function = input.cases.iter().any(|case| {
        matches!(
            case.formats.pick(Output::Display),
            Some(FormatBody::Function(_))
        ) || matches!(
            case.formats.pick(Output::DisplayAlt),
            Some(FormatBody::Function(_))
        )
    });
    let display = if display_uses_function {
        format_generics(input, &[Output::Display, Output::DisplayAlt, Output::Debug])
    } else {
        format_generics(input, &[Output::Display, Output::DisplayAlt])
    };
    let (_, type_generics, _) = display.split_for_impl();
    let mut max_fields = 0;
    for case in &input.cases {
        if case.variant.is_none() {
            continue;
        }

        for (index, field) in case.fields.iter().enumerate() {
            if field.used_in_format {
                max_fields = max_fields.max(index + 1);
            }
        }
    }
    let field_locals: Vec<_> = (0..max_fields)
        .map(|index| binding(&input.names, &format!("__er_{index}")))
        .collect();

    if input.cases.iter().all(|case| case.formats.shared_display()) {
        let body = body::debug(input, formatter, &field_locals);
        let er_path = &input.options.er_path;
        let (params, bounds) = (parameters(&display), predicates(&display));
        return quote!(#er_path::__er_derived! { fmt [#params] [#name #type_generics] [#bounds] self #formatter { #body } });
    }

    let debug_uses_function = input.cases.iter().any(|case| {
        matches!(
            case.formats.pick(Output::Debug),
            Some(FormatBody::Function(_))
        )
    });
    let debug = if debug_uses_function {
        format_generics(input, &[Output::Display, Output::DisplayAlt, Output::Debug])
    } else {
        format_generics(input, &[Output::Debug])
    };
    let display_body = body::display(input, formatter, &field_locals);
    let debug_body = body::debug(input, formatter, &field_locals);

    let er_path = &input.options.er_path;
    let (display_params, display_bounds) = (parameters(&display), predicates(&display));
    let (debug_params, debug_bounds) = (parameters(&debug), predicates(&debug));
    quote! {
        #er_path::__er_derived! { fmt_one Debug [#debug_params] [#name #type_generics] [#debug_bounds] self #formatter { #debug_body } }
        #er_path::__er_derived! { fmt_one Display [#display_params] [#name #type_generics] [#display_bounds] self #formatter { #display_body } }
    }
}

pub fn parameters(generics: &syn::Generics) -> TokenStream {
    if generics.params.is_empty() {
        return TokenStream::new();
    }

    let mut generics = generics.clone();
    for parameter in &mut generics.params {
        match parameter {
            syn::GenericParam::Type(parameter) => {
                parameter.default = None;
            }
            syn::GenericParam::Const(parameter) => {
                parameter.default = None;
            }
            syn::GenericParam::Lifetime(_) => {}
        }
    }
    let parameters = generics.params.iter();
    quote!(#(#parameters,)*)
}

pub fn predicates(generics: &syn::Generics) -> TokenStream {
    let predicates = generics
        .where_clause
        .iter()
        .flat_map(|clause| &clause.predicates);
    quote!(#(#predicates,)*)
}
