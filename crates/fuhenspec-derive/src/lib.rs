// SPDX-License-Identifier: Apache-2.0
#![doc = include_str!("../.fuhenaudit/readmes/assets/banner.svg")]
//! fuhenspec-derive — proc-macro support for `fuhenspec`'s `Versioned`
//! derive.
//!
//! Implements the additive-evolution versioning contract of the wire types:
//! - [`Versioned`] implements `fuhenspec::versioned::VersionedPayload`
//!   (`VERSION` + `RANGE` + `API`) on the annotated struct;
//! - with `#[versioned(from = Previous)]` it also generates
//!   `From<Previous> for Self`, mapping fields by name: fields marked
//!   `#[versioned(default)]` are filled with `Default::default()` (they are
//!   the additive fields of this version); every other field is cloned from
//!   `Previous` through the hidden per-field accessors that the same derive
//!   generates on `Previous`.
//!
//! The generated code is `no_std`-clean (field reads + `Default` only); the
//! proc-macro machinery (`syn`/`quote`/`proc-macro2`) never leaks into it.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::{Data, DeriveInput, Field, Fields, LitInt, Path, parse_macro_input};

mod features_catalog;

/// Derives the `fuhenspec::versioned::VersionedPayload` trait for a struct
/// with named fields and, optionally, `From<Previous> for Self`.
///
/// `fuhenspec` is only a dev-dependency of this proc-macro crate, so these
/// docs name the trait in plain code spans instead of intra-doc links (a link
/// to a dev-dependency cannot resolve for the library target).
///
/// Struct attributes (`#[versioned(...)]`):
/// - `api = N` — **required**: the API family this contract belongs to, i.e.
///   the `api` tag every envelope carrying this payload must declare. One
///   value per contract family, stable across its additive versions.
/// - `version = N` — the wire version this struct's payload represents
///   (defaults to `1`; also the max of the accepted range).
/// - `accepts = M` — oldest accepted version; the accepted range is
///   `M..=version` (defaults to `version`, i.e. strict equality when
///   `accepts` is absent).
/// - `from = Previous` — path of the previous version struct; generates
///   `From<Previous> for Self`. `Previous` must also derive `Versioned` so
///   its hidden per-field accessors exist.
///
/// Field attributes:
/// - `#[versioned(default)]` — additive field of this version; the
///   generated `From` fills it with `Default::default()`.
///
/// Rejected at compile time, with an explicit message, instead of emitting
/// invalid code: non-struct and unnamed-field inputs, generic structs (a wire
/// contract must be a concrete type), a missing `api`, `version = 0` (wire
/// versions start at 1), an `accepts` above `version`, and duplicated or
/// unknown attributes. Raw field identifiers (`r#type`) are supported: the
/// generated accessor drops the `r#` prefix.
#[proc_macro_derive(Versioned, attributes(versioned))]
pub fn derive_versioned(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(&input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.into_compile_error().into(),
    }
}

/// Parsed `#[versioned(...)]` struct attributes.
#[derive(Default)]
struct VersionedArgs {
    api: Option<u16>,
    version: Option<u16>,
    accepts: Option<u16>,
    from: Option<Path>,
}

/// Resolves the path the generated code must use to reach the contract:
/// the `fuhenspec` facade when the consumer depends on it, the
/// `fuhenspec-compat` facade when that is what the consumer imports, and the
/// renamed dependency name when Cargo declares one (the crate can be renamed
/// in `Cargo.toml`). Falls back to `::fuhenspec` when neither is declared.
fn crate_path() -> TokenStream2 {
    fn resolve(crate_: &str, from_itself: &str) -> Option<TokenStream2> {
        match crate_name(crate_) {
            Ok(FoundCrate::Itself) => {
                let ident = syn::Ident::new(from_itself, proc_macro2::Span::call_site());
                Some(quote!(::#ident))
            }
            Ok(FoundCrate::Name(name)) => {
                let ident = syn::Ident::new(&name, proc_macro2::Span::call_site());
                Some(quote!(::#ident))
            }
            Err(_) => None,
        }
    }
    if let Some(path) = resolve("fuhenspec", "fuhenspec") {
        return path;
    }
    if let Some(path) = resolve("fuhenspec-compat", "fuhenspec_compat") {
        return path;
    }
    quote!(::fuhenspec)
}

/// Expands the `Versioned` derive for `input`.
fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let krate = crate_path();
    let name = input.ident.clone();
    let args = parse_struct_args(input)?;
    let fields = named_fields(input)?;
    let default_flags = fields
        .iter()
        .map(|field| is_default_field(field))
        .collect::<syn::Result<Vec<_>>>()?;

    if !input.generics.params.is_empty() || input.generics.where_clause.is_some() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "`Versioned` does not support generic structs: a wire contract must be a concrete type",
        ));
    }
    let version = args.version.unwrap_or(1);
    if version == 0 {
        return Err(syn::Error::new_spanned(
            input,
            "`#[versioned(version = 0)]` is not a valid wire version: versions start at 1",
        ));
    }
    let accepts = args.accepts.unwrap_or(version);
    // An explicit `accepts` above `version` would produce an inverted
    // (empty) `VersionRange` — every `validate` would fail at runtime with
    // no compile-time signal. Reject the invalid contract here instead.
    if let Some(explicit) = args.accepts
        && explicit > version
    {
        return Err(syn::Error::new_spanned(
            input,
            "`#[versioned(accepts = N)]` cannot exceed `version` — it would produce an inverted (empty) version range",
        ));
    }
    // The API family is required: a contract that does not declare it could
    // never be validated against an envelope, which is exactly the hole this
    // attribute closes.
    let Some(api) = args.api else {
        return Err(syn::Error::new_spanned(
            input,
            "`#[versioned(api = N)]` is required: every wire contract must declare the API family its envelopes carry",
        ));
    };
    let range = quote! { #krate::versioned::VersionRange::new(#accepts, #version) };

    // Hidden per-field accessors: a later version builds `From<Previous>`
    // from these without knowing `Previous`'s definition.
    let accessors = fields.iter().map(|field| {
        let field_ident = field.ident.as_ref().expect("named fields have idents");
        // `unraw()` keeps raw identifiers (`r#type`) legal: the generated name
        // must not carry the `r#` prefix.
        let accessor = format_ident!("_versioned_{}", field_ident.unraw());
        let ty = &field.ty;
        quote! {
            #[doc(hidden)]
            #[allow(non_snake_case, dead_code)]
            pub const fn #accessor(&self) -> &#ty {
                &self.#field_ident
            }
        }
    });

    let from_impl = args.from.as_ref().map(|previous| {
        let from_fields = fields.iter().zip(&default_flags).map(|(field, &default)| {
            let field_ident = field.ident.as_ref().expect("named fields have idents");
            if default {
                quote! { #field_ident: ::core::default::Default::default() }
            } else {
                let accessor = format_ident!("_versioned_{}", field_ident.unraw());
                quote! { #field_ident: value.#accessor().clone() }
            }
        });
        quote! {
            impl ::core::convert::From<#previous> for #name {
                #[inline]
                fn from(value: #previous) -> Self {
                    Self { #(#from_fields),* }
                }
            }
        }
    });

    Ok(quote! {
        impl #krate::versioned::VersionedPayload for #name {
            const VERSION: u16 = #version;
            const RANGE: #krate::versioned::VersionRange = #range;
            const API: u16 = #api;
        }
        impl #name {
            #(#accessors)*
        }
        #from_impl
    })
}

/// Collects the named fields of `input`, rejecting other shapes.
fn named_fields(input: &DeriveInput) -> syn::Result<Vec<&Field>> {
    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => Ok(named.named.iter().collect()),
            Fields::Unit | Fields::Unnamed(_) => Err(syn::Error::new_spanned(
                input,
                "`Versioned` derive only supports structs with named fields",
            )),
        },
        Data::Enum(_) | Data::Union(_) => Err(syn::Error::new_spanned(
            input,
            "`Versioned` derive only supports structs (sum-type payloads use the `Oneof` TLV envelope)",
        )),
    }
}

/// Parses the `#[versioned(...)]` struct attributes.
fn parse_struct_args(input: &DeriveInput) -> syn::Result<VersionedArgs> {
    let mut args = VersionedArgs::default();
    for attr in &input.attrs {
        if !attr.path().is_ident("versioned") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("api") {
                if args.api.is_some() {
                    return Err(meta.error("duplicate `api` attribute"));
                }
                let lit: LitInt = meta.value()?.parse()?;
                args.api = Some(lit.base10_parse()?);
                Ok(())
            } else if meta.path.is_ident("version") {
                if args.version.is_some() {
                    return Err(meta.error("duplicate `version` attribute"));
                }
                let lit: LitInt = meta.value()?.parse()?;
                args.version = Some(lit.base10_parse()?);
                Ok(())
            } else if meta.path.is_ident("accepts") {
                if args.accepts.is_some() {
                    return Err(meta.error("duplicate `accepts` attribute"));
                }
                let lit: LitInt = meta.value()?.parse()?;
                args.accepts = Some(lit.base10_parse()?);
                Ok(())
            } else if meta.path.is_ident("from") {
                if args.from.is_some() {
                    return Err(meta.error("duplicate `from` attribute"));
                }
                let path: Path = meta.value()?.parse()?;
                args.from = Some(path);
                Ok(())
            } else {
                Err(meta.error(
                    "unknown `versioned` attribute; expected `api`, `version`, `accepts` or `from`",
                ))
            }
        })?;
    }
    Ok(args)
}

/// Whether the field carries `#[versioned(default)]` (an additive field).
fn is_default_field(field: &Field) -> syn::Result<bool> {
    let mut default = false;
    for attr in &field.attrs {
        if !attr.path().is_ident("versioned") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("default") {
                if default {
                    return Err(meta.error("duplicate `default` field attribute"));
                }
                default = true;
                Ok(())
            } else {
                Err(meta.error("unknown `versioned` field attribute; expected `default`"))
            }
        })?;
    }
    Ok(default)
}
