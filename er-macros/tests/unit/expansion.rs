use quote::quote;

#[test]
pub fn format_options() -> syn::Result<()> {
    for options in [
        quote!(fmt_display = "first", fmt_display = "second"),
        quote!(fmt_display_alt = "first", fmt_display_alt = "second"),
        quote!(fmt_debug = "first", fmt_debug = "second"),
        quote!(fmt = "first", fmt = "second"),
        quote!(fmt_display =),
        quote!(fmt_display_alt =),
        quote!(fmt_display_alt = 85),
        quote!(fmt_debug = 85),
        quote!(fmt_display = "{unknown}"),
        quote!(fmt_display_alt = "{unknown}"),
        quote!(fmt_debug = "{unknown}"),
    ] {
        let item = syn::parse2(quote! {
            #[er(#options)]
            struct Example;
        })?;
        assert!(crate::generate::expand(&item).is_err(), "{options}");
    }
    Ok(())
}

#[test]
pub fn named_positions() -> syn::Result<()> {
    for format in [
        "{}",
        "{0}",
        "{00}",
        "{value:0$}",
        "{value..0}",
        "{value.}",
        "{value.0 + 1}",
    ] {
        let item = syn::parse2(quote! {
            #[er(fmt = #format)]
            struct Named { value: u8 }
        })?;

        assert!(crate::generate::expand(&item).is_err(), "{format}");
    }
    Ok(())
}

#[test]
pub fn position_overflow() -> syn::Result<()> {
    for format in [
        "{9999999999999999999999999999999999999999}",
        "{0:9999999999999999999999999999999999999999$}",
    ] {
        let item = syn::parse2(quote! {
            #[er(fmt = #format)]
            struct Tuple(u8);
        })?;

        assert!(crate::generate::expand(&item).is_err(), "{format}");
    }
    Ok(())
}

#[test]
pub fn std_error_options() -> syn::Result<()> {
    for options in [
        quote!(std_error),
        quote!(output = top, std_error, std_error),
        quote!(output = top, std_error = true),
        quote!(output = report, std_error()),
    ] {
        let item = syn::parse2(quote! {
            #[er(wrap(#options))]
            struct Example;
        })?;
        assert!(crate::generate::expand(&item).is_err());
    }
    Ok(())
}

#[test]
pub fn no_new_options() -> syn::Result<()> {
    for source in [
        "#[er(no_new, no_new)] struct Data;",
        "#[er(no_new = true)] struct Data;",
        "#[er(no_new())] struct Data;",
        "enum Data { #[er(no_new = true)] Value }",
    ] {
        let item = syn::parse_str(source)?;
        assert!(crate::generate::expand(&item).is_err(), "{source}");
    }

    let field = syn::parse_quote!(
        struct Data {
            #[er(no_new)]
            value: u8,
        }
    );
    let error = crate::generate::expand(&field).unwrap_err();
    assert_eq!(
        error.to_string(),
        "`no_new` goes on the type or an enum variant"
    );
    Ok(())
}

#[test]
pub fn default_options() -> syn::Result<()> {
    for source in [
        "#[er(default)] struct Data;",
        "#[er(default)] enum Data { Failed }",
        "struct Data { #[er(default, default)] value: u8 }",
        "struct Data { #[er(default =)] value: u8 }",
        "struct Data { #[er(default())] value: u8 }",
        "enum Data { Value(#[er(default)] u8) }",
        "enum Data { #[er(default, default)] Failed }",
        "enum Data { #[er(default = 1)] Failed }",
        "enum Data { #[er(default())] Failed }",
        "enum Data { #[er(default)] First, #[er(default)] Second }",
        "#[er(no_new)] enum Data { #[er(default)] Failed }",
        "enum Data { #[er(default, no_new)] Failed }",
        "enum Data { #[non_exhaustive] #[er(default)] Failed }",
        "enum Data { #[er(default)] Failed { #[er(default)] a: u8, b: u8 } }",
    ] {
        let item = syn::parse_str(source)?;
        assert!(crate::generate::expand(&item).is_err(), "{source}");
    }

    for source in [
        "enum Data { #[er(default)] Failed(&'static str), TooLarge { bytes: usize } }",
        "enum Data { #[er(default)] Failed { msg: &'static str, #[er(default)] retryable: bool }, Other(u8) }",
        "struct Data { #[er(default = [0; 4])] value: [u8; 4] }",
    ] {
        let item = syn::parse_str(source)?;
        assert!(crate::generate::expand(&item).is_ok(), "{source}");
    }
    Ok(())
}

#[test]
pub fn source_options() -> syn::Result<()> {
    for code in [
        "struct Data { #[er(source, source)] cause: u8 }",
        "struct Data { #[er(source = true)] cause: u8 }",
        "struct Data { #[er(source())] cause: u8 }",
        "struct Data { #[er(source(wrong))] cause: u8 }",
        "struct Data { #[er(source(deref, deref))] cause: u8 }",
        "struct Data { #[er(source(deref = true))] cause: u8 }",
        "struct Data { #[er(source(deref), source)] cause: u8 }",
        "struct Data { #[er(show_in_parent)] cause: u8 }",
        "struct Data { #[er(source, show_in_parent, show_in_parent)] cause: u8 }",
        "struct Data { #[er(source, show_in_parent = true)] cause: u8 }",
        "struct Data { #[er(source, show_in_parent, fmt_skip)] cause: u8 }",
        "#[er(source)] struct Data;",
        "enum Data { #[er(source)] Failed(u8) }",
        "struct Data(#[er(source)] u8, #[er(source)] u8);",
        "enum Data { Failed { #[er(source)] first: u8, #[er(source)] second: u8 } }",
    ] {
        let item = syn::parse_str(code)?;
        assert!(crate::generate::expand(&item).is_err(), "{code}");
    }

    let item = syn::parse_str("struct Data(#[er(source)] std::io::Error);")?;
    assert!(crate::format::expand(&item).is_err());
    Ok(())
}

#[test]
pub fn source_grouping_is_deterministic() -> syn::Result<()> {
    let tied = syn::parse_quote! {
        enum Tied {
            FirstA(#[er(source)] std::io::Error),
            FirstB(#[er(source)] std::io::Error),
            SecondA(#[er(source)] std::fmt::Error),
            SecondB(#[er(source)] std::fmt::Error),
        }
    };
    let expected = crate::generate::expand(&tied)?.to_string();
    assert!(expected.contains("let __er_source = match self"));
    for _ in 0..32 {
        assert_eq!(crate::generate::expand(&tied)?.to_string(), expected);
    }
    Ok(())
}

#[test]
pub fn into_options() -> syn::Result<()> {
    for code in [
        "struct Data { #[er(into_top)] kind: E }",
        "struct Data { #[er(into_snapshot)] report: S }",
        "struct Data { #[er(into_report_string)] report: S }",
        "#[er(into_report_string)] struct Data;",
    ] {
        let item = syn::parse_str(code)?;
        assert!(crate::generate::expand(&item).is_err(), "{code}");
    }
    Ok(())
}
