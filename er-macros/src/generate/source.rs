use crate::{
    input::{
        Input,
        attrs::SourceMode,
        bounds::{
            FormatBounds, bound_key,
            impls::{is_qualified_self, is_self_path},
        },
    },
    names::{binding, plain},
    walk::walk_type,
};
use proc_macro2::TokenStream;
use quote::quote;
use std::cmp::Reverse;
use std::collections::HashSet;
use syn::{Fields, GenericArgument, PathArguments, Type, parse_quote, spanned::Spanned as _};

pub fn implementation(input: &Input<'_>, er_path: &syn::Path) -> TokenStream {
    let name = &input.item.ident;
    let mut generics = input.item.generics.clone();
    if !input.parameters.is_empty() {
        generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(Self: ::core::fmt::Display + ::core::fmt::Debug));
    }

    if !input
        .cases
        .iter()
        .flat_map(|case| &case.fields)
        .any(|field| field.options.source.is_some())
    {
        let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
        return quote! {
            impl #impl_generics ::core::error::Error for #name #type_generics #where_clause {}
        };
    }

    let type_name = plain(name);
    let source = binding(&input.names, "__er_source");

    let source_ref = binding(&input.names, "__ErSourceRef");
    let as_dyn = quote!(#er_path::er_internal::impls::source::ErAsDynError);

    let mut bounded = HashSet::new();
    let mut source_shape = None;
    let mut no_source = false;

    let mut source_cases = Vec::new();
    let mut groups: Vec<((String, SourceMode), usize, usize)> = Vec::new();
    let multi_case = input.cases.len() > 1;

    for case in &input.cases {
        let Some((index, field)) = case
            .fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.options.source.is_some())
        else {
            no_source = true;
            continue;
        };

        let mode = field
            .options
            .source
            .map_or(SourceMode::Normal, |source| source.mode);
        let group = if multi_case {
            bound_key(&field.item.ty).map(|key| {
                let key = (key, mode);
                if let Some((_, first, count)) = groups.iter_mut().find(|(other, ..)| *other == key)
                {
                    *count += 1;
                    return *first;
                }

                let first = source_cases.len();
                groups.push((key, first, 1));
                first
            })
        } else {
            None
        };
        source_cases.push((case, index, field, mode, group));
    }

    let dominant_group = groups
        .iter()
        .filter(|(.., count)| *count >= 2)
        .max_by_key(|(_, first, count)| (*count, Reverse(*first)))
        .map(|(_, first, _)| *first);

    let mut arms = Vec::with_capacity(source_cases.len() + usize::from(no_source));
    let mut dominant_converted = None;
    let source_tokens = quote!(#source);
    let pass_source = quote!(=> #source);

    for (position, (case, index, field, mode, group)) in source_cases.into_iter().enumerate() {
        let target = match case.variant {
            Some(variant) => quote!(Self::#variant),
            None => quote!(Self),
        };
        let mut pattern = match case.shape {
            Fields::Named(_) => {
                let field = &field.item.ident;
                quote!(#target { #field: #source, .. })
            }
            Fields::Unnamed(_) => {
                let fields = (0..case.fields.len()).map(|position| {
                    if position == index {
                        quote!(#source)
                    } else {
                        quote!(_)
                    }
                });
                quote!(#target(#(#fields),*))
            }
            Fields::Unit => target,
        };

        let is_dominant = dominant_group.is_some() && group == dominant_group;
        if is_dominant && dominant_converted.is_some() {
            pattern.extend(pass_source.clone());
            arms.push(pattern);
            continue;
        }

        let (ty, converted, pointer) = value(
            input,
            &field.item.ty,
            source_tokens.clone(),
            &source,
            &source_ref,
            mode,
        );

        if group.is_none_or(|first| position == first) {
            if let Some(pointer) = pointer {
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote!(#pointer: ::core::ops::Deref));
            }
            let bound = if matches!(&ty, Type::TraitObject(_)) {
                // `source()` returns a `'static` error, so a trait object here has to be `'static` too.
                let mut types = Vec::new();
                let mut bounds = FormatBounds::new(&type_name, &input.parameters, &mut types, true);
                walk_type(&mut bounds, &ty);
                bounds.uses_parameters.then(|| quote!('static))
            } else if matches!(&ty, Type::Path(path) if path.qself.is_none()
                && (is_self_path(&path.path, &type_name) || is_qualified_self(&path.path, &type_name)))
            {
                Some(quote!('static))
            } else {
                let mut types = Vec::new();
                let mut bounds =
                    FormatBounds::new(&type_name, &input.parameters, &mut types, false);
                walk_type(&mut bounds, &ty);
                bounds.uses_parameters.then(|| quote!(#as_dyn + 'static))
            };
            if let Some(bound) = bound
                && bound_key(&ty).is_none_or(|key| bounded.insert(key))
            {
                let ty: Type = if let Some(probe) = option_probe(input, &ty) {
                    generics
                        .make_where_clause()
                        .predicates
                        .push(parse_quote!(#ty: 'static));
                    let helpers = quote!(#er_path::er_internal::impls::source);
                    source_shape = Some(quote!(use #helpers::ErSourceShape as _;));
                    parse_quote!(<#ty as #helpers::ErSourceTarget<{ #helpers::ErSourceRef::<#probe>::__ER_OPTION }>>::Target)
                } else {
                    ty
                };
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote!(#ty: #bound));
            }
        }

        if is_dominant {
            dominant_converted = Some(converted);
            pattern.extend(pass_source.clone());
            arms.push(pattern);
        } else if dominant_group.is_some() {
            arms.push(quote!(#pattern => return #converted));
        } else {
            arms.push(quote!(#pattern => #converted));
        }
    }

    let body = if let Some(converted) = dominant_converted {
        if no_source {
            arms.push(quote!(_ => return ::core::option::Option::None));
        }
        quote! {
            let #source = match self { #(#arms),* };
            #converted
        }
    } else {
        if no_source {
            arms.push(quote!(_ => ::core::option::Option::None));
        }
        quote!(match self { #(#arms),* })
    };

    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    quote! {
        #source_shape
        impl #impl_generics ::core::error::Error for #name #type_generics #where_clause {
            fn source(&self) -> ::core::option::Option<&(dyn ::core::error::Error + 'static)> {
                use #er_path::er_internal::impls::source::{
                    ErAsSource as _, ErSourceOption as _, ErSourceRef as #source_ref,
                    ErSourceUnwrap as _,
                };
                #body
            }
        }
    }
}

// `Wrapper<T>` might be an alias for Option, ask Rust so the where clause matches what the body picks.
fn option_probe(input: &Input<'_>, ty: &Type) -> Option<syn::TypePath> {
    let Type::Path(path) = ty else { return None };
    if path.qself.is_some() || input.item.generics.where_clause.is_some() {
        return None;
    }

    let mut probe = path.clone();
    let mut segments = probe.path.segments.iter_mut().rev();
    let segment = segments.next()?;
    if segments.any(|segment| {
        !segment.arguments.is_empty()
            || segment.ident == "Self"
            || input.parameters.contains(&plain(&segment.ident))
    }) {
        return None;
    }

    let PathArguments::AngleBracketed(arguments) = &mut segment.arguments else {
        return None;
    };
    if arguments.args.len() != 1 {
        return None;
    }
    let GenericArgument::Type(argument) = arguments.args.first_mut()? else {
        return None;
    };
    let Type::Path(parameter) = argument else {
        return None;
    };
    let ident = parameter.path.get_ident()?;
    if !input
        .item
        .generics
        .type_params()
        .any(|param| param.ident == *ident && param.bounds.is_empty())
    {
        return None;
    }

    *argument = parse_quote!(());
    Some(probe)
}

fn known_pointer_path(path: &syn::Path, er_path: &syn::Path, last: &syn::Ident) -> bool {
    if path.segments.len() == 1 {
        return true;
    }

    if plain(last) == "ErShared" {
        return path.segments.len() == er_path.segments.len() + 1
            && path
                .segments
                .iter()
                .zip(&er_path.segments)
                .all(|(left, right)| plain(&left.ident) == plain(&right.ident));
    }

    matches!(
        plain(&path.segments[0].ident).as_str(),
        "std" | "alloc" | "core"
    )
}

pub fn value(
    input: &Input<'_>,
    ty: &Type,
    reference: TokenStream,
    source: &syn::Ident,
    source_ref: &syn::Ident,
    mode: SourceMode,
) -> (Type, TokenStream, Option<Type>) {
    match ty {
        Type::TraitObject(_) => {
            return (
                ty.clone(),
                quote!(::core::option::Option::Some(#reference)),
                None,
            );
        }
        Type::Paren(ty) => return value(input, &ty.elem, reference, source, source_ref, mode),
        Type::Group(ty) => return value(input, &ty.elem, reference, source, source_ref, mode),
        Type::Reference(ty) => {
            return value(
                input,
                &ty.elem,
                quote!(&**#reference),
                source,
                source_ref,
                mode,
            );
        }
        _ => (),
    }

    if let Type::Path(path) = ty
        && path.qself.is_none()
        && let Some(segment) = path.path.segments.last()
        && let PathArguments::AngleBracketed(arguments) = &segment.arguments
        && let Some(GenericArgument::Type(inner)) = arguments.args.first()
        && known_pointer_path(&path.path, &input.options.er_path, &segment.ident)
    {
        match plain(&segment.ident).as_str() {
            "Box" | "Rc" | "Arc" | "ErShared" => {
                return value(
                    input,
                    inner,
                    quote!(::core::ops::Deref::deref(#reference)),
                    source,
                    source_ref,
                    SourceMode::Normal,
                );
            }
            "Option" => {
                let (ty, inner, pointer) =
                    value(input, inner, quote!(#source), source, source_ref, mode);
                return (
                    ty,
                    quote! {
                        match #reference {
                            ::core::option::Option::Some(#source) => #inner,
                            ::core::option::Option::None => ::core::option::Option::None,
                        }
                    },
                    pointer,
                );
            }
            _ => (),
        }
    }

    if mode == SourceMode::Deref {
        let target = parse_quote!(<#ty as ::core::ops::Deref>::Target);
        let type_name = plain(&input.item.ident);
        let mut types = Vec::new();
        let mut bounds = FormatBounds::new(&type_name, &input.parameters, &mut types, true);
        walk_type(&mut bounds, ty);
        if !bounds.uses_parameters {
            return (
                target,
                quote! {{
                    let #source_ref(#source) =
                        (&#source_ref(::core::ops::Deref::deref(#reference))).__er_source_option()?;
                    let #source_ref(#source) = (&#source_ref(#source)).__er_source_unwrap();
                    ::core::option::Option::Some(#source)
                }},
                None,
            );
        }

        let (ty_target, converted, _) = value(
            input,
            &target,
            quote!(::core::ops::Deref::deref(#reference)),
            source,
            source_ref,
            SourceMode::Normal,
        );
        return (ty_target, converted, Some(ty.clone()));
    }

    let as_source = syn::Ident::new("__er_as_source", ty.span());
    (
        ty.clone(),
        quote! {{
            let #source_ref(#source) = (&#source_ref(#reference)).__er_source_option()?;
            #source_ref::__er_finish((&#source_ref(#source)).#as_source())
        }},
        None,
    )
}
