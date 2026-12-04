pub mod body;

use crate::generate::{construct, impl_scope, warnings::warnings};
use crate::input::{
    Input,
    attrs::FieldMode,
    bounds::format_generics,
    format::{FormatBody, Output},
};
use crate::names::{binding, shield_bindings};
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
    let mut bindings = Vec::new();
    let formatting = implementations(&input, &formatter, &mut bindings);

    let needs_fields = input.cases.iter().any(|case| {
        case.default_variant
            || case
                .fields
                .iter()
                .any(|field| field.options.default.is_some() || field.options.src_location)
    });
    let (constructor_impls, constructors) =
        construct::implementations(&input, needs_fields, &mut bindings)?;
    let shields = shield_bindings(&bindings);
    let warnings = warnings(&input);

    let mut output = impl_scope([shields, formatting, constructor_impls, warnings]);
    output.extend(constructors);
    Ok(output)
}

pub fn implementations(
    input: &Input<'_>,
    formatter: &Ident,
    bindings: &mut Vec<Ident>,
) -> TokenStream {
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
    let (display_impl, type_generics, display_where) = display.split_for_impl();
    bindings.push(formatter.clone());
    let mut max_fields = 0;
    for case in &input.cases {
        if case.variant.is_none() {
            continue;
        }

        for (index, field) in case.fields.iter().enumerate() {
            if field.options.mode == FieldMode::Normal && field.used_in_format {
                max_fields = max_fields.max(index + 1);
            }
        }
    }
    let field_locals: Vec<_> = (0..max_fields)
        .map(|index| binding(&input.names, &format!("__er_{index}")))
        .collect();
    bindings.extend(field_locals.iter().cloned());

    let shared_display = input.cases.iter().all(|case| {
        case.formats.display.is_none()
            && case.formats.display_alt.is_none()
            && case.formats.debug.is_none()
    });
    if shared_display {
        let body = body::debug(input, formatter, &field_locals);
        return quote! {
            impl #display_impl ::core::fmt::Debug for #name #type_generics #display_where {
                fn fmt(&self, #formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(self, #formatter)
                }
            }
            impl #display_impl ::core::fmt::Display for #name #type_generics #display_where {
                fn fmt(&self, #formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    #body
                }
            }
        };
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
    let (debug_impl, _, debug_where) = debug.split_for_impl();
    let display_body = body::display(input, formatter, &field_locals);
    let debug_body = body::debug(input, formatter, &field_locals);

    quote! {
        impl #debug_impl ::core::fmt::Debug for #name #type_generics #debug_where {
            fn fmt(&self, #formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #debug_body
            }
        }
        impl #display_impl ::core::fmt::Display for #name #type_generics #display_where {
            fn fmt(&self, #formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #display_body
            }
        }
    }
}
