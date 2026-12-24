//! Derive macros for [`hl7-core`](https://crates.io/crates/hl7-core): map a
//! struct's fields to HL7® v2 message paths once, in the type definition,
//! instead of writing the same accessor calls at every call site.
//!
//! This crate is not used directly. `hl7-core` re-exports both macros behind
//! its `derive` feature, so the dependency to add is:
//!
//! ```toml
//! hl7-core = { version = "0.2", features = ["derive"] }
//! ```
//!
//! Keeping the macros in a crate of their own is what lets the default
//! build of `hl7-core` keep its two small dependencies: `syn` and `quote` are
//! compiled only for callers who ask for the macros.
//!
//! ```ignore
//! use hl7_core::v2::{FromHl7, ToHl7, Raw};
//!
//! #[derive(FromHl7, ToHl7)]
//! struct Result {
//!     #[hl7("OBX-3.1")]   code: String,
//!     #[hl7("OBX-5")]     value: Option<String>,
//!     #[hl7("OBX-6.1")]   units: Option<String>,
//!     #[hl7(nested)]      patient: Patient,   // its own FromHl7
//!     #[hl7(raw)]         raw: Raw,           // the escape hatch
//! }
//! ```
//!
//! One attribute per field, and a field with none is skipped on read
//! (it must implement [`Default`]) and on write:
//!
//! | attribute | on read | on write |
//! |---|---|---|
//! | `#[hl7("PID-5.1")]` | read the path | write the path |
//! | `#[hl7(nested)]` | the field's own `FromHl7` | the field's own `ToHl7` |
//! | `#[hl7(raw)]` | the whole message | skipped |
//! | none | `Default::default()` | skipped |
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.
//!
//! ## When `hl7-core` is not called `hl7_core::v2`
//!
//! The generated code names the crate absolutely, as `::hl7_core::v2`, so that it
//! works wherever the type is defined without the caller importing
//! anything. A caller who reaches `hl7-core` through the `hl7` umbrella crate
//! (`hl7 = { version = "0.10", features = ["derive"] }`) or renames the
//! dependency (`hl7 = { package = "hl7-core" }`) has no `::hl7_core::v2` for the macro
//! to reach, and the generated code stops compiling. Say where it is
//! instead, once, on the struct:
//!
//! ```ignore
//! #[derive(FromHl7)]
//! #[hl7(crate = hl7::v2)]    // or `crate = "::some::path::to::hl7_core::v2"`
//! struct Patient {
//!     #[hl7("PID-5.1")] family: String,
//! }
//! ```

// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

use proc_macro::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Field, Fields, Ident, LitStr, Path, Token, parse_macro_input};

/// Derive `FromHl7`: read each annotated field from its path.
///
/// See the crate documentation for the attributes. Only structs with named
/// fields are supported; a tuple struct has no field names to map, and an
/// enum has no single shape to read.
#[proc_macro_derive(FromHl7, attributes(hl7))]
pub fn derive_from_hl7(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    from_hl7(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive `ToHl7`: write each annotated field back to its path.
///
/// Writing needs the segments to exist already; build the message with
/// `hl7_core::v2::Builder` (whose `encode` method takes a `ToHl7`) or add them
/// with `Message::append_segment`.
#[proc_macro_derive(ToHl7, attributes(hl7))]
pub fn derive_to_hl7(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    to_hl7(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// What one field's `#[hl7(...)]` attribute asked for.
enum Mapping {
    /// `#[hl7("PID-5.1")]`
    Path(LitStr),
    /// `#[hl7(nested)]`
    Nested,
    /// `#[hl7(raw)]`
    Raw,
    /// No attribute at all.
    None,
}

fn from_hl7(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let krate = crate_path(input)?;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let mut reads = Vec::new();
    for (ident, field) in named_fields(input)? {
        let ty = &field.ty;
        reads.push(match mapping(field)? {
            Mapping::Path(path) => quote! {
                #ident: <#ty as #krate::FromHl7Value>::from_hl7_value(message, #path)?
            },
            Mapping::Nested => quote! {
                #ident: <#ty as #krate::FromHl7>::from_hl7(message)?
            },
            Mapping::Raw => quote! {
                #ident: ::core::convert::Into::into(
                    #krate::Raw::new(::core::clone::Clone::clone(message))
                )
            },
            Mapping::None => quote! {
                #ident: ::core::default::Default::default()
            },
        });
    }
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #krate::FromHl7 for #name #type_generics #where_clause {
            fn from_hl7(message: &#krate::Message) -> ::core::result::Result<Self, #krate::Error> {
                let _ = message;
                ::core::result::Result::Ok(#name { #(#reads),* })
            }
        }
    })
}

fn to_hl7(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let krate = crate_path(input)?;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let mut writes = Vec::new();
    for (ident, field) in named_fields(input)? {
        let ty = &field.ty;
        match mapping(field)? {
            Mapping::Path(path) => writes.push(quote! {
                <#ty as #krate::ToHl7Value>::to_hl7_value(&self.#ident, message, #path)?;
            }),
            Mapping::Nested => writes.push(quote! {
                <#ty as #krate::ToHl7>::to_hl7(&self.#ident, message)?;
            }),
            // The raw message is where the struct came from, not something
            // to write back over it.
            Mapping::Raw | Mapping::None => {}
        }
    }
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #krate::ToHl7 for #name #type_generics #where_clause {
            fn to_hl7(
                &self,
                message: &mut #krate::Message,
            ) -> ::core::result::Result<(), #krate::Error> {
                let _ = message;
                #(#writes)*
                ::core::result::Result::Ok(())
            }
        }
    })
}

/// The struct's named fields, or an error explaining what this macro maps.
/// The struct's fields, each with its name: a `Fields::Named` field always
/// has one, so the pairing leaves no `Option` for a caller to unwrap.
fn named_fields(input: &DeriveInput) -> syn::Result<impl Iterator<Item = (&Ident, &Field)>> {
    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => Ok(named
                .named
                .iter()
                .filter_map(|field| field.ident.as_ref().map(|ident| (ident, field)))),
            other => Err(syn::Error::new(
                other.span(),
                "hl7-core derives map field names to HL7 paths, so the struct needs named fields",
            )),
        },
        Data::Enum(_) | Data::Union(_) => Err(syn::Error::new(
            input.ident.span(),
            "hl7-core derives apply to structs; an enum or union has no single message shape",
        )),
    }
}

/// Read one field's `#[hl7(...)]` attribute.
/// Where the generated code should look for `hl7-core`.
///
/// `::hl7_core::v2` unless the struct says otherwise with `#[hl7(crate = ...)]`,
/// which is what a caller who renamed the dependency needs: the generated
/// code names the crate absolutely so that it compiles wherever the type is
/// defined, and an absolute name that does not exist is a compile error the
/// caller cannot work around from their side.
///
/// The value is a path, written bare (`crate = hl7::v2`) or quoted
/// (`crate = "::vendor::hl7_core::v2"`); the quoted form is there because that is
/// how the rest of the ecosystem spells it.
fn crate_path(input: &DeriveInput) -> syn::Result<Path> {
    let mut resolved: Option<Path> = None;
    for attribute in &input.attrs {
        if !attribute.path().is_ident("hl7") {
            continue;
        }
        if resolved.is_some() {
            return Err(syn::Error::new(
                attribute.span(),
                "a struct takes at most one #[hl7(...)] attribute",
            ));
        }
        resolved = Some(
            attribute.parse_args_with(|stream: syn::parse::ParseStream| {
                stream.parse::<Token![crate]>().map_err(|_| {
                    syn::Error::new(
                        attribute.span(),
                        "the only #[hl7(...)] option on a struct is `crate = ...`; \
                         path attributes belong on fields",
                    )
                })?;
                stream.parse::<Token![=]>()?;
                if stream.peek(LitStr) {
                    return stream.parse::<LitStr>()?.parse();
                }
                stream.parse()
            })?,
        );
    }
    Ok(resolved.unwrap_or_else(|| syn::parse_quote!(::hl7_core::v2)))
}

fn mapping(field: &Field) -> syn::Result<Mapping> {
    let mut found = Mapping::None;
    for attribute in &field.attrs {
        if !attribute.path().is_ident("hl7") {
            continue;
        }
        if !matches!(found, Mapping::None) {
            return Err(syn::Error::new(
                attribute.span(),
                "a field takes one #[hl7(...)] attribute",
            ));
        }
        // Three spellings: a path literal, `nested`, or `raw`.
        found = attribute.parse_args_with(|input: syn::parse::ParseStream| {
            if input.peek(LitStr) {
                let lit: LitStr = input.parse()?;
                if let Err(reason) = validate_path(&lit.value()) {
                    return Err(syn::Error::new(
                        lit.span(),
                        format!("invalid HL7 path {:?}: {reason}", lit.value()),
                    ));
                }
                return Ok(Mapping::Path(lit));
            }
            let word: syn::Ident = input.parse()?;
            match word.to_string().as_str() {
                "nested" => Ok(Mapping::Nested),
                "raw" => Ok(Mapping::Raw),
                other => Err(syn::Error::new(
                    word.span(),
                    format!(
                        "unknown #[hl7(...)] option {other:?}; expected a path such as \
                         #[hl7(\"PID-5.1\")], or `nested`, or `raw`"
                    ),
                )),
            }
        })?;
    }
    Ok(found)
}

/// Compile-time check for `er7::Path` syntax: `SEG([occ])?(-field([rep])?(.comp(.sub)?)?)?`
/// with 1-based positive indices, catching typos before runtime.
fn validate_path(path: &str) -> Result<(), &'static str> {
    let (seg_part, rest) = match path.split_once('-') {
        Some((seg, tail)) => (seg, Some(tail)),
        None => (path, None),
    };
    let (seg_name, _) = split_optional_index(seg_part)?;
    if seg_name.is_empty() || !seg_name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("expected a non-empty ASCII segment name");
    }
    let Some(rest) = rest else {
        return Ok(());
    };
    let mut dots = rest.split('.');
    let field_part = dots.next().unwrap_or("");
    let (field_num, _) = split_optional_index(field_part)?;
    parse_positive(field_num)?;
    if let Some(comp) = dots.next() {
        parse_positive(comp)?;
    }
    if let Some(sub) = dots.next() {
        parse_positive(sub)?;
    }
    if dots.next().is_some() {
        return Err("path has more than segment, field, component, and subcomponent");
    }
    Ok(())
}

fn split_optional_index(part: &str) -> Result<(&str, Option<usize>), &'static str> {
    if let Some((head, tail)) = part.split_once('[') {
        let index = tail.strip_suffix(']').ok_or("unclosed '[' in index")?;
        Ok((head, Some(parse_positive(index)?)))
    } else if part.contains(']') {
        Err("unexpected ']' without '['")
    } else {
        Ok((part, None))
    }
}

fn parse_positive(digits: &str) -> Result<usize, &'static str> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("expected a 1-based positive integer");
    }
    let value: usize = digits.parse().map_err(|_| "index is out of range")?;
    if value == 0 {
        return Err("indices are 1-based and cannot be 0");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;

    fn resolved(attributes: &str) -> String {
        let input: DeriveInput = syn::parse_str(&format!("{attributes} struct S {{ f: u32 }}"))
            .expect("test input parses");
        crate_path(&input)
            .expect("crate path resolves")
            .to_token_stream()
            .to_string()
            .replace(' ', "")
    }

    #[test]
    fn defaults_to_the_absolute_crate_name() {
        assert_eq!(resolved("#[allow(dead_code)]"), "::hl7_core::v2");
    }

    #[test]
    fn a_bare_path_is_taken_as_written() {
        assert_eq!(resolved("#[hl7(crate = hl7)]"), "hl7");
        assert_eq!(
            resolved("#[hl7(crate = ::vendor::hl7_core::v2)]"),
            "::vendor::hl7_core::v2"
        );
        assert_eq!(resolved("#[hl7(crate = crate::renamed)]"), "crate::renamed");
    }

    #[test]
    fn a_quoted_path_is_the_same_thing() {
        assert_eq!(
            resolved(r#"#[hl7(crate = "::vendor::hl7_core::v2")]"#),
            "::vendor::hl7_core::v2"
        );
    }

    #[test]
    fn a_struct_attribute_that_is_not_crate_says_so() {
        let input: DeriveInput =
            syn::parse_str("#[hl7(\"PID-5\")] struct S { f: u32 }").expect("test input parses");
        let error = crate_path(&input)
            .err()
            .expect("attribute must be rejected");
        assert!(error.to_string().contains("belong on fields"), "{error}");

        let duplicate: DeriveInput =
            syn::parse_str("#[hl7(crate = hl7)] #[hl7(crate = hl7)] struct S { f: u32 }")
                .expect("test input parses");
        let error = crate_path(&duplicate)
            .err()
            .expect("duplicate attribute must be rejected");
        assert!(error.to_string().contains("at most one"), "{error}");
    }

    #[test]
    fn rejects_shapes_and_field_attributes_it_cannot_map() {
        for source in ["struct S(u32);", "enum S { A }", "union S { a: u32 }"] {
            let input: DeriveInput = syn::parse_str(source).unwrap();
            assert!(named_fields(&input).is_err(), "accepted {source}");
            assert!(from_hl7(&input).is_err());
            assert!(to_hl7(&input).is_err());
        }
        for source in [
            r"#[hl7(crate)] struct S { f: u32 }",
            r#"#[hl7(crate = "123")] struct S { f: u32 }"#,
            r"struct S { #[hl7(123)] f: u32 }",
            r"struct S { #[hl7(raw)] #[hl7(nested)] f: u32 }",
            r"struct S { #[hl7(other)] f: u32 }",
            r#"struct S { #[hl7("")] f: u32 }"#,
            r#"struct S { #[hl7("PID[0]-1")] f: u32 }"#,
            r#"struct S { #[hl7("PID-1[0]")] f: u32 }"#,
            r#"struct S { #[hl7("PID-0")] f: u32 }"#,
            r#"struct S { #[hl7("PID-5.0")] f: u32 }"#,
            r#"struct S { #[hl7("PID-5.1.0")] f: u32 }"#,
            r#"struct S { #[hl7("PID-5.1.2.3")] f: u32 }"#,
            r#"struct S { #[hl7("PID[1")] f: u32 }"#,
            r#"struct S { #[hl7("PID1]")] f: u32 }"#,
            r#"struct S { #[hl7("PID-999999999999999999999999")] f: u32 }"#,
            r#"struct S { #[hl7("PID-abc")] f: u32 }"#,
        ] {
            let input: DeriveInput = syn::parse_str(source).unwrap();
            assert!(from_hl7(&input).is_err(), "from_hl7 accepted {source}");
            assert!(to_hl7(&input).is_err(), "to_hl7 accepted {source}");
        }
        for valid in ["PID", "PID[2]", "PID-5", "OBX[1]-5[2].1.2"] {
            assert!(validate_path(valid).is_ok(), "rejected {valid}");
        }
    }

    #[test]
    fn both_directions_generate_every_mapping_shape() {
        let input: DeriveInput = syn::parse_str(
            r#"struct S {
                #[hl7("PID-1")] value: String,
                #[hl7(nested)] nested: N,
                #[hl7(raw)] raw: R,
                defaulted: u32,
            }"#,
        )
        .unwrap();
        let from = from_hl7(&input).unwrap().to_string();
        let to = to_hl7(&input).unwrap().to_string();
        assert!(from.contains("FromHl7Value"));
        assert!(from.contains("FromHl7"));
        assert!(from.contains("clone"));
        assert!(from.contains("default"));
        assert!(to.contains("ToHl7Value"));
        assert!(to.contains("ToHl7"));
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn a_path_takes_only_name_characters_and_plain_digits() {
        assert!(validate_path("ZA1-1").is_ok());
        // `er7` refuses this one, so it could only ever fail at run time.
        assert!(validate_path("Z_1-1").is_err());
        assert!(validate_path("P#D-1").is_err());
        assert!(parse_positive("+1").is_err());
        assert_eq!(parse_positive("12"), Ok(12));
    }
}
