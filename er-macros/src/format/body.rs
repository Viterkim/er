use crate::fields::{FieldValue, with_fields};
use crate::input::{
    Case, Constructors, Input,
    attrs::FieldMode,
    format::{ArgumentUse, Format, FormatBody, FormatTrait, Output},
};
use crate::names::plain;
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::{Data, Fields, Ident, Index, LitStr, Member, spanned::Spanned as _};

pub fn display(input: &Input<'_>, formatter: &Ident, field_locals: &[Ident]) -> TokenStream {
    let type_name = plain(&input.item.ident);
    let mut arms = Vec::new();
    let mut shared = false;
    for case in &input.cases {
        // With generics Debug can need more bounds than Display.
        if input.parameters.is_empty() && case.formats.shared_display() {
            shared = true;
            continue;
        }

        let normal = case_body(
            input,
            &type_name,
            case,
            Output::Display,
            formatter,
            field_locals,
        );
        let body = if case.formats.display_alt.is_some() {
            let alternate = case_body(
                input,
                &type_name,
                case,
                Output::DisplayAlt,
                formatter,
                field_locals,
            );
            quote!(if #formatter.alternate() { #alternate } else { #normal })
        } else {
            normal
        };

        if case.variant.is_none() {
            return body;
        }
        let pattern = variant_pattern(case, field_locals);
        arms.push(quote!(#pattern => { #body }));
    }

    if shared {
        arms.push(quote!(_ => ::core::fmt::Debug::fmt(self, #formatter)));
    }
    quote!(match self { #(#arms),* })
}

enum DebugArm {
    Label(LitStr),
    NamedField,
    TupleField,
    Other,
}

fn classify_debug_arm(input: &Input<'_>, type_name: &str, case: &Case<'_>) -> DebugArm {
    match case.formats.debug.as_ref().or(case.formats.shared.as_ref()) {
        None => {
            let mut printed = case
                .fields
                .iter()
                .filter(|field| field.printed_by_default());
            match (printed.next(), printed.next()) {
                (None, _) => DebugArm::Label(case_label(input, type_name, case)),
                (Some(field), None) if field.options.src_location => DebugArm::Other,
                (Some(_), None) => match case.shape {
                    Fields::Named(_) => DebugArm::NamedField,
                    Fields::Unnamed(_) => DebugArm::TupleField,
                    Fields::Unit => DebugArm::Label(case_label(input, type_name, case)),
                },
                (Some(_), Some(_)) => DebugArm::Other,
            }
        }
        Some(FormatBody::Template(format)) if format.arguments.is_empty() => {
            DebugArm::Label(literal_text(format))
        }
        _ => DebugArm::Other,
    }
}

pub fn debug(input: &Input<'_>, formatter: &Ident, field_locals: &[Ident]) -> TokenStream {
    let type_name = plain(&input.item.ident);
    if let Data::Struct(_) = &input.item.data {
        return case_body(
            input,
            &type_name,
            &input.cases[0],
            Output::Debug,
            formatter,
            field_locals,
        );
    }

    if input.cases.is_empty() {
        return quote!(match *self {});
    }

    let mut label_count = 0usize;
    let mut named_count = 0usize;
    let mut tuple_count = 0usize;
    let kinds: Vec<_> = input
        .cases
        .iter()
        .map(|case| {
            let kind = classify_debug_arm(input, &type_name, case);
            match &kind {
                DebugArm::Label(_) => label_count += 1,
                DebugArm::NamedField => named_count += 1,
                DebugArm::TupleField => tuple_count += 1,
                DebugArm::Other => {}
            }
            kind
        })
        .collect();

    let er_path = &input.options.er_path;
    let rest = quote!({ .. });
    if label_count == input.cases.len()
        || (label_count >= 2 && label_count >= named_count && label_count >= tuple_count)
    {
        let arms = input.cases.iter().zip(&kinds).map(|(case, kind)| {
            if let DebugArm::Label(label) = kind {
                let variant = case.variant;
                let fields = (!matches!(case.shape, Fields::Unit)).then_some(&rest);
                quote!(Self::#variant #fields => #label)
            } else {
                let pattern = variant_pattern(case, field_locals);
                let body = case_body(
                    input,
                    &type_name,
                    case,
                    Output::Debug,
                    formatter,
                    field_locals,
                );
                quote!(#pattern => return { #body })
            }
        });
        return quote!(#formatter.write_str(match self { #(#arms),* }));
    }

    if named_count >= 2 && named_count >= tuple_count {
        let arms = input.cases.iter().zip(&kinds).map(|(case, kind)| {
            let pattern = variant_pattern(case, field_locals);
            if matches!(kind, DebugArm::NamedField) {
                let label = case_label(input, &type_name, case);
                let fields = default_fields(input, case, field_locals);
                let field = fields[0].entry();
                quote!(#pattern => (#label, #field))
            } else {
                let body = case_body(
                    input,
                    &type_name,
                    case,
                    Output::Debug,
                    formatter,
                    field_locals,
                );
                quote!(#pattern => return { #body })
            }
        });
        return quote!(#er_path::er_internal::debug_field(#formatter, match self { #(#arms),* }));
    }

    if tuple_count >= 2 {
        let arms = input.cases.iter().zip(&kinds).map(|(case, kind)| {
            let pattern = variant_pattern(case, field_locals);
            if matches!(kind, DebugArm::TupleField) {
                let label = case_label(input, &type_name, case);
                let fields = default_fields(input, case, field_locals);
                let field = fields[0].entry();
                quote!(#pattern => (#label, #field))
            } else {
                let body = case_body(
                    input,
                    &type_name,
                    case,
                    Output::Debug,
                    formatter,
                    field_locals,
                );
                quote!(#pattern => return { #body })
            }
        });
        return quote!(#er_path::er_internal::debug_tuple_field(#formatter, match self { #(#arms),* }));
    }

    let arms = input.cases.iter().map(|case| {
        let pattern = variant_pattern(case, field_locals);
        let body = case_body(
            input,
            &type_name,
            case,
            Output::Debug,
            formatter,
            field_locals,
        );
        quote!(#pattern => { #body })
    });

    quote!(match self { #(#arms),* })
}

pub fn case_body(
    input: &Input<'_>,
    type_name: &str,
    case: &Case<'_>,
    output: Output,
    formatter: &Ident,
    field_locals: &[Ident],
) -> TokenStream {
    match case.formats.pick(output) {
        Some(FormatBody::Template(format)) => {
            template_body(input, case, format, formatter, field_locals)
        }
        Some(FormatBody::Function(path)) => {
            let span = Span::call_site().located_at(path.span());
            let mut formatter = formatter.clone();
            formatter.set_span(formatter.span().located_at(span));
            quote_spanned!(span => #path(self, #formatter))
        }
        None => default_body(input, type_name, case, formatter, field_locals),
    }
}

fn variant_pattern(case: &Case<'_>, field_locals: &[Ident]) -> TokenStream {
    if let [field] = case.fields.as_slice()
        && field.used_in_format
    {
        let variant = case.variant;
        let local = &field_locals[0];

        return match &field.item.ident {
            Some(name) => quote!(Self::#variant { #name: #local }),
            None => quote!(Self::#variant(#local)),
        };
    }

    let mut patterns = Vec::with_capacity(case.fields.len());
    for (index, field) in case.fields.iter().enumerate() {
        let pattern = if field.used_in_format {
            FieldValue::Binding(&field_locals[index])
        } else {
            FieldValue::Tokens(quote!(_))
        };
        patterns.push(pattern);
    }

    let variant = case.variant;
    with_fields(case, quote!(Self::#variant), &patterns)
}

pub fn template_body(
    input: &Input<'_>,
    case: &Case<'_>,
    format: &Format,
    formatter: &Ident,
    field_locals: &[Ident],
) -> TokenStream {
    if format.arguments.is_empty() {
        let literal = literal_text(format);

        return quote!(#formatter.write_str(#literal));
    }

    let mut arguments = Vec::new();
    for (argument, usage) in &format.arguments {
        let field = &case.fields[argument.field];
        let value = field_value(input, case, argument.field, field_locals, false);

        let value = if argument.members.is_empty() || field.options.mode == FieldMode::Censor {
            value
        } else {
            let members = &argument.members;
            quote_spanned!(field.item.ty.span()=> (#value)#(.#members)*)
        };

        let unsized_tail = case.variant.is_none()
            && argument.field + 1 == case.fields.len()
            && matches!(
                case.constructors,
                Constructors::Disabled | Constructors::NonExhaustive
            );
        let borrow = unsized_tail || !argument.members.is_empty();

        // An extra borrow lets format_args! take an unsized value, but changes the address printed by :p.
        arguments.push(match usage {
            ArgumentUse::Value(FormatTrait::Pointer) | ArgumentUse::Count => value,
            ArgumentUse::Value(_) if borrow => quote_spanned!(field.item.ty.span()=> &(#value)),
            ArgumentUse::Value(_) => value,
        });
    }

    let literal = &format.literal;
    quote!(#formatter.write_fmt(::core::format_args!(#literal, #(#arguments),*)))
}

fn literal_text(format: &Format) -> LitStr {
    let text = format.literal.value().replace("{{", "{").replace("}}", "}");
    LitStr::new(&text, format.literal.span())
}

struct Printed {
    name: Option<LitStr>,
    value: TokenStream,
}
impl Printed {
    fn arguments(&self) -> TokenStream {
        let (name, value) = (self.name.iter(), &self.value);
        quote!(#(#name,)* #value)
    }

    fn entry(&self) -> TokenStream {
        match &self.name {
            Some(name) => {
                let value = &self.value;
                quote!((#name, #value))
            }
            None => self.value.clone(),
        }
    }
}

fn default_fields(input: &Input<'_>, case: &Case<'_>, field_locals: &[Ident]) -> Vec<Printed> {
    let mut fields = Vec::new();
    for (index, field) in case.fields.iter().enumerate() {
        if !field.printed_by_default() {
            continue;
        }

        let reference = if field.options.src_location && field.options.mode == FieldMode::Normal {
            let er_path = &input.options.er_path;
            let value = field_value(input, case, index, field_locals, false);
            quote!(&#er_path::er_internal::ShortLocation(#value))
        } else {
            field_value(input, case, index, field_locals, true)
        };

        fields.push(Printed {
            name: field
                .item
                .ident
                .as_ref()
                .map(|name| LitStr::new(&plain(name), name.span())),
            value: reference,
        });
    }

    fields
}

pub fn default_body(
    input: &Input<'_>,
    type_name: &str,
    case: &Case<'_>,
    formatter: &Ident,
    field_locals: &[Ident],
) -> TokenStream {
    let fields = default_fields(input, case, field_locals);
    let label = case_label(input, type_name, case);
    if fields.is_empty() {
        return quote!(#formatter.write_str(#label));
    }

    let er_path = &input.options.er_path;
    let named = matches!(case.shape, Fields::Named(_));
    if fields.len() <= 4 {
        let kind = if named { "named" } else { "tuple" };
        let print = format_ident!("{kind}_{}", fields.len());
        let fields = fields.iter().map(Printed::arguments);
        return quote!(#er_path::er_internal::#print(#formatter, #label, #(#fields),*));
    }

    let fields = fields.iter().map(Printed::entry);
    if named {
        quote!(#er_path::er_internal::debug_struct(#formatter, #label, &[#(#fields),*]))
    } else {
        quote!(#er_path::er_internal::debug_tuple(#formatter, #label, &[#(#fields),*]))
    }
}

fn case_label(input: &Input<'_>, type_name: &str, case: &Case<'_>) -> LitStr {
    let label = match case.variant {
        Some(variant) => {
            let variant_name = plain(variant);
            let mut full = String::with_capacity(type_name.len() + 2 + variant_name.len());
            full.push_str(type_name);
            full.push_str("::");
            full.push_str(&variant_name);
            full
        }
        None => type_name.to_owned(),
    };

    let name = case.variant.unwrap_or(&input.item.ident);
    LitStr::new(&label, name.span())
}

pub fn field_value(
    input: &Input<'_>,
    case: &Case<'_>,
    index: usize,
    field_locals: &[Ident],
    borrow: bool,
) -> TokenStream {
    let field = &case.fields[index];
    let value = if case.variant.is_some() {
        // Point a missing Debug or Display at the field, like the struct path does.
        let span = field.item.ty.span();
        let mut local = field_locals[index].clone();
        local.set_span(local.span().located_at(span));
        if borrow && field.options.mode != FieldMode::Censor {
            return quote!(#local);
        }
        quote_spanned!(span=> *#local)
    } else {
        let member = match &field.item.ident {
            Some(name) => Member::Named(name.clone()),
            None => Member::Unnamed(Index::from(index)),
        };
        // Span it on `self` so the error points at the field, not at whichever macro wrote the struct.
        let span = field.item.ty.span();
        let this = Ident::new("self", Span::call_site().located_at(span));
        quote_spanned!(span=> #this.#member)
    };

    let value = if field.options.mode == FieldMode::Censor {
        let er_path = &input.options.er_path;
        // Looks useless, but it stops the never read warning.
        quote!({
            let _ = &raw const #value;
            #er_path::er_internal::Censored
        })
    } else {
        value
    };

    if !borrow {
        value
    } else if case.variant.is_none() && index + 1 == case.fields.len() {
        quote_spanned!(field.item.ty.span()=> &&#value)
    } else {
        quote_spanned!(field.item.ty.span()=> &#value)
    }
}
