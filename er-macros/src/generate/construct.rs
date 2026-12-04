use super::{impl_scope, replace_self::ReplaceSelf};
use crate::fields::{FieldValue, option_inner, with_fields};
use crate::input::{Case, Constructors, Field, Input, attrs::FieldDefault, format::FormatBody};
use crate::names::{binding, is_snake_case, plain, shield_bindings, snake_case};
use proc_macro2::{Delimiter, Group, Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use std::collections::HashSet;
use syn::spanned::Spanned as _;
use syn::visit_mut::VisitMut as _;
use syn::{GenericParam, Generics, Ident, Path};

struct DefaultCase<'a> {
    case: &'a Case<'a>,
    method: Ident,
    arguments: Vec<Ident>,
}

pub fn implementations(
    input: &Input<'_>,
    with_fields: bool,
    bindings: &mut Vec<Ident>,
) -> syn::Result<(TokenStream, TokenStream)> {
    if input.options.no_new {
        return Ok((TokenStream::new(), TokenStream::new()));
    }

    let mut field_names = Vec::new();
    let (mut methods, default_case) = methods(input, &mut field_names)?;
    let (mut defaults, fields) = if with_fields {
        from_fields(
            input,
            &input.options.er_path,
            default_case.as_ref(),
            bindings,
        )
    } else {
        (TokenStream::new(), TokenStream::new())
    };

    if field_names.is_empty() {
        defaults.extend(fields);
        return Ok((defaults, methods));
    }

    methods.extend(fields);
    defaults.extend(scoped(input, &field_names, methods));
    Ok((defaults, TokenStream::new()))
}

fn methods<'a>(
    input: &'a Input<'a>,
    bindings: &mut Vec<Ident>,
) -> syn::Result<(TokenStream, Option<DefaultCase<'a>>)> {
    let name = &input.item.ident;
    let (impl_generics, type_generics, where_clause) = input.item.generics.split_for_impl();
    let variants: HashSet<_> = input
        .cases
        .iter()
        .filter_map(|case| case.variant.map(plain))
        .collect();
    let mut methods = TokenStream::new();
    let mut method_names = HashSet::with_capacity(variants.len());
    let mut default_case = None;
    let must_use = quote!(#[must_use]);
    let into = quote!(::core::convert::Into);

    for case in &input.cases {
        let vis = match case.constructors {
            Constructors::TypeVisibility => &input.item.vis,
            Constructors::Restricted(vis) => vis,
            Constructors::Disabled | Constructors::NonExhaustive => continue,
        };
        let (doc, method, target) = if let Some(variant) = case.variant {
            let text = snake_case(&plain(variant));
            if !method_names.insert(text.clone()) || variants.contains(&text) {
                return Err(syn::Error::new_spanned(
                    variant,
                    format!(
                        "two things want the constructor `{text}`, rename one so they stop fighting"
                    ),
                ));
            }

            let method = Ident::new_raw(&text, variant.span());
            let doc = format!("Creates `{name}::{variant}`.");
            (doc, method, quote!(Self::#variant))
        } else {
            (
                format!("Creates a new `{name}`."),
                format_ident!("new"),
                quote!(Self),
            )
        };

        let mut parameters = Vec::with_capacity(case.fields.len());
        let mut arguments = Vec::with_capacity(case.fields.len());
        for (index, field) in case.fields.iter().enumerate() {
            if field.options.src_location {
                arguments.push(None);
                continue;
            }

            let argument = argument_name(input, case, index, field);
            let ty = &field.item.ty;
            if field.options.exact {
                parameters.push(quote!(#argument: #ty));
            } else {
                parameters.push(quote!(#argument: impl #into<#ty>));
            }
            arguments.push(Some(argument));
        }

        let values: Vec<_> = case
            .fields
            .iter()
            .zip(&arguments)
            .map(|(field, argument)| match argument {
                None => FieldValue::Tokens(quote!(::core::panic::Location::caller())),
                Some(argument) if field.options.exact => FieldValue::Binding(argument),
                Some(argument) => FieldValue::Tokens(quote!(#into::into(#argument))),
            })
            .collect();

        let tracking = caller_tracking(case);
        let body = with_fields(case, target, &values);
        let case_arguments: Vec<_> = arguments.into_iter().flatten().collect();
        bindings.extend(case_arguments.iter().cloned());
        let wide = (parameters.len() > 7).then(|| quote!(#[allow(clippy::too_many_arguments)]));

        methods.extend(quote! {
            #[doc = #doc]
            #must_use
            #tracking
            #wide
            #vis fn #method(#(#parameters),*) -> Self {
                #body
            }
        });

        if matches!(case.constructors, Constructors::TypeVisibility)
            && (case.variant.is_none() || case.default_variant)
        {
            default_case = Some(DefaultCase {
                case,
                method,
                arguments: case_arguments,
            });
        }
    }

    if methods.is_empty() {
        return Ok((TokenStream::new(), default_case));
    }

    let methods = Group::new(Delimiter::Brace, methods);
    Ok((
        quote! {
            #[automatically_derived]
            impl #impl_generics #name #type_generics #where_clause #methods
        },
        default_case,
    ))
}

fn argument_name(input: &Input<'_>, case: &Case<'_>, index: usize, field: &Field<'_>) -> Ident {
    let name = match &field.item.ident {
        Some(name) => {
            let mut argument = name.clone();
            argument.set_span(Span::mixed_site());
            argument
        }
        None if case.fields.len() == 1 => format_ident!("value"),
        None => format_ident!("value{index}"),
    };
    let text = plain(&name);
    if input.scope_names.opaque || !is_snake_case(&text) || input.scope_names.names.contains(&text)
    {
        binding(&input.names, &format!("__er_arg_{index}"))
    } else {
        name
    }
}

fn from_fields(
    input: &Input<'_>,
    er_path: &Path,
    default_case: Option<&DefaultCase<'_>>,
    bindings: &mut Vec<Ident>,
) -> (TokenStream, TokenStream) {
    let Some(default_case) = default_case else {
        return (TokenStream::new(), TokenStream::new());
    };
    let case = default_case.case;
    let method = &default_case.method;
    let arguments = &default_case.arguments;

    let name = &input.item.ident;
    let mut generics = input.item.generics.clone();
    let (_, type_generics, _) = input.item.generics.split_for_impl();

    let fields = case
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| !field.options.src_location)
        .collect::<Vec<_>>();
    let mut types = Vec::with_capacity(fields.len());
    let mut bounds = Vec::new();
    for &(index, field) in &fields {
        let exact = exact_input(input, field, fields.len());
        let (ty, bound) = input_type(index, field, &mut generics, &input.names, exact);
        types.push(ty);
        bounds.extend(bound);
    }

    let payload = tuple_input(&types);
    let tracking = caller_tracking(case);
    let (impl_generics, _, _) = generics.split_for_impl();
    let where_clause = where_with(&generics, &bounds);

    let pattern = tuple_input(arguments);
    let defaults = from_defaults(input, case, er_path, bindings, &fields);
    let field_target = field_target(input, er_path, None);

    let fields = quote! {
        #field_target
        #[automatically_derived]
        impl #impl_generics #er_path::er_internal::ErFromFields<#payload> for #name #type_generics #where_clause {
            #[inline]
            #tracking
            fn er_from_fields(#pattern: #payload) -> Self {
                Self::#method(#(#arguments),*)
            }
        }
    };

    (defaults, fields)
}

fn has_user_code(input: &Input<'_>) -> bool {
    input.cases.iter().any(|case| {
        let formats = &case.formats;
        let function = [
            &formats.shared,
            &formats.display,
            &formats.display_alt,
            &formats.debug,
        ]
        .into_iter()
        .flatten()
        .any(|format| match format {
            FormatBody::Function(_) => true,
            FormatBody::Template(_) => false,
        });
        let expression = case
            .fields
            .iter()
            .filter_map(|field| field.options.default.as_ref())
            .any(|default| match default {
                FieldDefault::Expression(_) => true,
                FieldDefault::Trait => false,
            });

        function || expression
    })
}

pub fn scoped(input: &Input<'_>, field_names: &[Ident], items: TokenStream) -> TokenStream {
    // A field named `check` imports `drop as check`. Keep it out of user code like `#[er(default = check())]`.
    let shields = shield_bindings(field_names);
    if has_user_code(input) {
        impl_scope([shields, items])
    } else {
        [shields, items].into_iter().collect()
    }
}

fn field_target(input: &Input<'_>, er_path: &Path, form: Option<&TokenStream>) -> TokenStream {
    let form = form.map(|form| quote!(, #form));
    let name = &input.item.ident;
    let (_, type_generics, _) = input.item.generics.split_for_impl();
    let target = quote!(#name #type_generics);
    let payload = binding(&input.names, "__ErFields");

    let mut generics = input.item.generics.clone();
    if input.names.contains("Self") {
        let original = syn::parse_quote!(#target);
        ReplaceSelf {
            original: &original,
        }
        .visit_generics_mut(&mut generics);
    }
    let impl_generics = if generics.params.is_empty() {
        quote!(<#payload>)
    } else {
        generics
            .params
            .push(GenericParam::Type(payload.clone().into()));
        let (params, _, _) = generics.split_for_impl();
        quote!(#params)
    };
    let predicates = generics
        .where_clause
        .iter()
        .flat_map(|clause| &clause.predicates);

    quote! {
        impl #impl_generics #er_path::er_internal::ErFieldsFor<#target #form>
            for #er_path::er_internal::ErFieldInput<#payload>
        where #(#predicates,)* #target: #er_path::er_internal::ErFromFields<#payload #form> {}
    }
}

fn strip_parens(mut ty: &syn::Type) -> &syn::Type {
    loop {
        ty = match ty {
            syn::Type::Paren(paren) => &paren.elem,
            syn::Type::Group(group) => &group.elem,
            _ => return ty,
        };
    }
}

// () means "use the defaults" even when the sole defaulted field is Option<()>.
fn exact_input(_input: &Input<'_>, field: &Field<'_>, supplied: usize) -> bool {
    if field.options.exact || supplied != 1 || field.options.default.is_none() {
        return field.options.exact;
    }

    let Some(inner) = option_inner(strip_parens(&field.item.ty)) else {
        return false;
    };
    matches!(strip_parens(inner), syn::Type::Tuple(tuple) if tuple.elems.is_empty())
}

pub fn input_type(
    index: usize,
    field: &Field<'_>,
    generics: &mut Generics,
    reserved: &HashSet<String>,
    exact: bool,
) -> (TokenStream, Option<TokenStream>) {
    let ty = &field.item.ty;
    if exact {
        return (quote!(#ty), None);
    }

    let parameter = binding(reserved, &format!("__ErInput{index}"));
    generics
        .params
        .push(GenericParam::Type(parameter.clone().into()));
    let bound = quote!(#parameter: ::core::convert::Into<#ty>);

    (quote!(#parameter), Some(bound))
}

pub fn where_with(generics: &Generics, bounds: &[TokenStream]) -> TokenStream {
    if generics.where_clause.is_none() && bounds.is_empty() {
        return TokenStream::new();
    }

    let predicates = generics
        .where_clause
        .iter()
        .flat_map(|clause| &clause.predicates);
    quote!(where #(#predicates,)* #(#bounds,)*)
}

pub fn tuple_input<T: ToTokens>(items: &[T]) -> TokenStream {
    match items {
        [] => quote!(()),
        [item] => quote!(#item),
        _ => quote!((#(#items),*)),
    }
}

fn default_value(default: &FieldDefault, ty: &syn::Type) -> TokenStream {
    match default {
        FieldDefault::Trait => {
            quote_spanned!(ty.span()=> <#ty as ::core::default::Default>::default())
        }
        FieldDefault::Expression(expression @ (syn::Expr::Lit(_) | syn::Expr::Path(_))) => {
            quote!(#expression)
        }
        // A default can return the whole error. Give rustc another path through the struct literal
        // so it doesn't flag our generated fields as unreachable on 1.89.
        FieldDefault::Expression(expression) => quote! {
            '__er_default: {
                {
                    use ::core::mem::drop as __er_default_value;
                    if let ::core::option::Option::Some(__er_default_value) = ::core::option::Option::<#ty>::None {
                        break '__er_default __er_default_value;
                    }
                }
                #expression
            }
        },
    }
}

pub fn from_defaults(
    input: &Input<'_>,
    case: &Case<'_>,
    er_path: &Path,
    bindings: &mut Vec<Ident>,
    fields: &[(usize, &Field<'_>)],
) -> TokenStream {
    let defaults = fields
        .iter()
        .filter(|(_, field)| field.options.default.is_some())
        .count();

    (0..defaults)
        .map(|given| {
            let (supplied, omitted) = fields.split_at(fields.len() - defaults + given);
            from_some_defaults(input, case, er_path, bindings, given, supplied, omitted)
        })
        .collect()
}

fn from_some_defaults(
    input: &Input<'_>,
    case: &Case<'_>,
    er_path: &Path,
    bindings: &mut Vec<Ident>,
    given: usize,
    supplied: &[(usize, &Field<'_>)],
    omitted: &[(usize, &Field<'_>)],
) -> TokenStream {
    let name = &input.item.ident;
    let mut generics = input.item.generics.clone();
    let (_, type_generics, _) = input.item.generics.split_for_impl();

    let mut arguments = Vec::new();
    let mut types = Vec::new();
    let mut bounds = Vec::new();
    let mut next_types = Vec::new();
    let mut values = Vec::new();

    for &(index, field) in supplied {
        let field_ty = &field.item.ty;
        let exact = exact_input(input, field, supplied.len());
        let (ty, bound) = input_type(index, field, &mut generics, &input.names, exact);
        let argument = binding(&input.names, &format!("__er_value_{index}"));
        let value = if exact {
            quote!(#argument)
        } else {
            quote!(::core::convert::Into::into(#argument))
        };

        types.push(ty);
        bounds.extend(bound);
        arguments.push(argument);
        next_types.push(field_ty);
        values.push(value);
    }

    for &(_, field) in omitted {
        if matches!(field.options.default, Some(FieldDefault::Trait)) {
            let ty = &field.item.ty;
            bounds.push(quote_spanned!(ty.span()=> #ty: ::core::default::Default));
        }
    }

    let first = omitted[0].1;
    let field_ty = &first.item.ty;
    if let Some(default) = &first.options.default {
        values.push(default_value(default, field_ty));
        next_types.push(field_ty);
    }

    let next = given + 1;
    let next_form = if omitted.len() == 1 {
        quote!(#er_path::er_internal::ErFields)
    } else {
        quote!(#er_path::er_internal::ErDefaults<#next>)
    };
    let next_payload = tuple_input(&next_types);
    let next_arguments = tuple_input(&values);
    let body = quote!(<Self as #er_path::er_internal::ErFromFields<#next_payload, #next_form>>::er_from_fields(#next_arguments));
    let (impl_generics, _, _) = generics.split_for_impl();
    let where_clause = where_with(&generics, &bounds);
    let tracking = caller_tracking(case);
    let payload = tuple_input(&types);
    let pattern = tuple_input(&arguments);
    bindings.extend(arguments);

    let form = quote!(#er_path::er_internal::ErDefaults<#given>);
    let field_target = field_target(input, er_path, Some(&form));

    quote! {
        #field_target
        #[automatically_derived]
        impl #impl_generics #er_path::er_internal::ErFromFields<#payload, #form> for #name #type_generics #where_clause {
            #[inline]
            #tracking
            fn er_from_fields(#pattern: #payload) -> Self {
                #body
            }
        }
    }
}

pub fn caller_tracking(case: &Case<'_>) -> TokenStream {
    if case.fields.iter().any(|field| field.options.src_location) {
        quote!(#[track_caller])
    } else {
        TokenStream::new()
    }
}
