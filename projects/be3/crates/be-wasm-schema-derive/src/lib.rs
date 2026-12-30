//! `#[derive(Schema)]`: be-wasm-schema's `Encode` and `Decode`, numbered by the crate's
//! `schema.lock`.
//!
//! The lockfile is read at `CARGO_MANIFEST_DIR` (buck passes every crate's `schema.lock` and
//! `schema.frozen` to its compiles, projects/monorepo/buck/rust/defs.bzl). The ids are the ones
//! be-wasm-schema-lock's `numbered` gives, which are the ones ./scripts/verify writes into the
//! next lockfile, so a change compiles before the lockfile is rewritten. Two checks are the
//! compiler's, as associated consts the encode, decode and describe functions force: that a frozen type
//! holds only frozen types (`Encode::FROZEN`), and that a field added to it after freezing
//! decodes when missing. And each frozen type without type parameters gets a test, which checks
//! its descriptor and golden bytes against its record in `schema.frozen` (be-wasm-schema's
//! frozen.rs).

use be_wasm_schema_lock::{
    Described, Entry, FROZEN_FILE, Lock, frozen_record, has_schema_word, keeps_what_it_gains,
    locked_frozen, numbered, read_beside, schema_default, schema_secrecy, schema_value,
    schema_with,
};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{
    Data, DeriveInput, Fields, FieldsNamed, GenericParam, Ident, Lifetime, parse_macro_input,
    parse_quote,
};

#[proc_macro_derive(Schema, attributes(schema))]
pub fn derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(&input) {
        Ok(tokens) => tokens.into(),
        Err(errors) => {
            let errors = errors
                .into_iter()
                .map(|error| syn::Error::new(Span::call_site(), error).to_compile_error());
            quote!(#(#errors)*).into()
        }
    }
}

fn read_lock() -> Result<Lock, Vec<String>> {
    match read_beside(be_wasm_schema_lock::FILE).map_err(|error| vec![error])? {
        Some(text) => Lock::parse(&text).map_err(|error| vec![error]),
        None => Ok(Lock::default()),
    }
}

/// The generics of the two impls: every type parameter bound by `Encode`, or by `Decode<'de>`
/// with `'de` the type's own lifetime or one added.
struct Generics {
    encode: syn::Generics,
    decode: syn::Generics,
    de: Lifetime,
    /// Whether the type has type parameters, so its checks are forced only where it is used.
    generic: bool,
}

impl Generics {
    fn of(input: &DeriveInput) -> Self {
        let mut encode = input.generics.clone();
        for param in encode.type_params_mut() {
            param.bounds.push(parse_quote!(::be_wasm_schema::Encode));
        }
        let own = input
            .generics
            .lifetimes()
            .next()
            .map(|param| param.lifetime.clone());
        let de = own
            .clone()
            .unwrap_or_else(|| Lifetime::new("'de", Span::call_site()));
        let mut decode = input.generics.clone();
        for param in decode.type_params_mut() {
            param
                .bounds
                .push(parse_quote!(::be_wasm_schema::Decode<#de>));
        }
        if own.is_none() {
            decode
                .params
                .insert(0, GenericParam::Lifetime(parse_quote!(#de)));
        }
        Generics {
            encode,
            decode,
            de,
            generic: input.generics.type_params().next().is_some(),
        }
    }
}

/// What the derive writes for each kind of type.
struct Body {
    wire: TokenStream,
    encode: TokenStream,
    extra_encode: TokenStream,
    describe: TokenStream,
    examples: TokenStream,
    decode: TokenStream,
    extra_decode: TokenStream,
}

fn expand(input: &DeriveInput) -> Result<TokenStream, Vec<String>> {
    let lock = read_lock()?;
    let entries = numbered(input, &lock)?;
    keeps_what_it_gains(input, &entries[0].1).map_err(|error| vec![error])?;
    let s = quote!(::be_wasm_schema);
    let name = &input.ident;
    let type_name = name.to_string();
    let frozen = entries[0].0.frozen;
    let newtype = matches!(
        &input.data,
        Data::Struct(data) if matches!(data.fields, Fields::Unnamed(_))
    );
    if schema_secrecy(&input.attrs).is_some() && !newtype {
        return Err(vec![format!(
            "{type_name}: only a newtype says how secret it is (`#[schema(secrecy = ...)]`)"
        )]);
    }
    let generics = Generics::of(input);
    let de = &generics.de;
    let (encode_impl, _, encode_where) = generics.encode.split_for_impl();
    let (decode_impl, _, decode_where) = generics.decode.split_for_impl();
    let (_, ty_generics, _) = input.generics.split_for_impl();
    let ty = quote!(#name #ty_generics);
    let mirrored = mirrored(input).map_err(|error| vec![error])?;
    let arguments = input.generics.type_params().map(|param| &param.ident);
    // The path its descriptor names it by, with its type arguments' shapes.
    let path = quote! {
        let __arguments: &[#s::Shape] = &[#(<#arguments as #s::Encode>::describe(d)),*];
        let __path = #s::Describer::path(::core::module_path!(), #type_name, __arguments);
    };

    let grows = has_schema_word(&input.attrs, "grows");
    let parameters: Vec<_> = input
        .generics
        .type_params()
        .map(|param| &param.ident)
        .collect();
    let mut checks = Checks {
        frozen,
        grows,
        ..Checks::default()
    };
    let body = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => {
                let entry = entry(&entries, &type_name);
                let message = Message::new(fields, entry, &type_name, de, &mut checks);
                let encode = message.encode(&quote!(self.));
                let decode = message.decode(&quote!(Self));
                let absent = message.absent(&quote!(Self));
                let optional = message.optional();
                let definition = message.definition(entry);
                let example = message.example(&quote!(Self));
                Body {
                    wire: quote!(#s::Wire::Message),
                    encode: quote!(#encode Ok(())),
                    extra_encode: quote!(),
                    describe: quote!(#path d.define(__path, |d| #definition)),
                    examples: quote!(#example.into_iter().collect()),
                    decode: quote!(let mut reader = #s::Reader::of(value)?; #decode),
                    extra_decode: quote! {
                        const OPTIONAL: bool = #optional;
                        fn absent() -> ::std::option::Option<Self> { #absent }
                    },
                }
            }
            Fields::Unit => {
                let unit_entry = entry(&entries, &type_name);
                let retired = retired(unit_entry);
                let skipped = retired_ids(unit_entry);
                let skipped = (!skipped.is_empty()).then(|| quote!(#(#skipped)|* => {}));
                Body {
                    wire: quote!(#s::Wire::Message),
                    encode: quote!(Ok(())),
                    extra_encode: quote!(),
                    describe: quote! {
                        #path
                        d.define(__path, |_| #s::Definition::Struct {
                            keeps_unknown: false,
                            fields: ::std::vec![#(#retired),*],
                        })
                    },
                    examples: quote!(::std::vec![Self]),
                    decode: quote! {
                        let mut reader = #s::Reader::of(value)?;
                        while !reader.is_empty() {
                            let key = reader.field()?.0;
                            match key.id {
                                #skipped
                                _ => { #s::understood(key)?; }
                            }
                        }
                        Ok(Self)
                    },
                    extra_decode: quote! {
                        const OPTIONAL: bool = true;
                        fn absent() -> ::std::option::Option<Self> { Some(Self) }
                    },
                }
            }
            Fields::Unnamed(fields) => {
                let inner = &fields.unnamed[0].ty;
                // Says of `value` how secret it is.
                let marks = schema_secrecy(&input.attrs).map(|secrecy| {
                    quote! {
                        let secrecy: fn(&Self) -> #s::Secrecy = #secrecy;
                        let mut marks = |value: &Self| __w.mark(secrecy(value));
                    }
                });
                let mark = marks.as_ref().map(|marks| quote!(#marks marks(self);));
                let mark_each = marks.map(|marks| quote!(#marks items.iter().for_each(marks);));
                checks.holds(inner, &type_name);
                Body {
                    wire: quote!(<#inner as #s::Encode>::WIRE),
                    encode: quote!(#mark #s::Encode::encode(&self.0, __w)),
                    extra_encode: quote! {
                        const LIST: #s::ListForm = <#inner as #s::Encode>::LIST;
                        const INTEGER: ::std::option::Option<#s::Integer> =
                            <#inner as #s::Encode>::INTEGER;
                        fn is_absent(&self) -> bool { #s::Encode::is_absent(&self.0) }
                        fn encode_list(
                            items: &[Self],
                            __w: &mut #s::Writer,
                        ) -> ::std::result::Result<(), #s::Error> {
                            #mark_each
                            #s::encode_items(items.iter().map(|item| &item.0), __w)
                        }
                        fn encode_field(
                            &self,
                            key: #s::Key,
                            __w: &mut #s::Writer,
                        ) -> ::std::result::Result<(), #s::Error> {
                            #mark
                            #s::Encode::encode_field(&self.0, key, __w)
                        }
                    },
                    describe: quote! {
                        #path
                        d.define(__path, |d| {
                            #s::Definition::Newtype(<#inner as #s::Encode>::describe(d))
                        })
                    },
                    examples: quote! {
                        <#inner as #s::Encode>::examples(depth).into_iter().map(Self).collect()
                    },
                    decode: quote!(<#inner as #s::Decode<#de>>::decode(value).map(Self)),
                    extra_decode: quote! {
                        const OPTIONAL: bool = <#inner as #s::Decode<#de>>::OPTIONAL;
                        fn absent() -> ::std::option::Option<Self> {
                            <#inner as #s::Decode<#de>>::absent().map(Self)
                        }
                        fn decode_field(
                            value: ::std::option::Option<#s::Value<#de>>,
                        ) -> ::std::result::Result<Self, #s::Error> {
                            <#inner as #s::Decode<#de>>::decode_field(value).map(Self)
                        }
                        fn decode_list(
                            value: #s::Value<#de>,
                        ) -> ::std::result::Result<::std::vec::Vec<Self>, #s::Error> {
                            let items = <#inner as #s::Decode<#de>>::decode_list(value)?;
                            #s::charge_items::<Self>(items.len())?;
                            ::std::result::Result::Ok(items.into_iter().map(Self).collect())
                        }
                    },
                }
            }
        },
        Data::Enum(data) => {
            let entry = entry(&entries, &type_name);
            let mut encode_arms = Vec::new();
            let mut decode_arms = Vec::new();
            let mut variants = Vec::new();
            let mut examples = Vec::new();
            let mut unknown_arm = quote! {
                _ => {
                    #s::understood(key)?;
                    Err(#s::Error::new(#s::ErrorKind::UnknownVariant(key.id)))
                }
            };
            let mut growth = match grows {
                true => quote!(Refused),
                false => quote!(Never),
            };
            let mut unknown_case = None;
            let mut default = None;
            for variant in &data.variants {
                let ident = &variant.ident;
                let variant_name = ident.to_string();
                if has_schema_word(&variant.attrs, "unknown") {
                    encode_arms.push(quote!(Self::#ident(kept) => kept.write(__w),));
                    unknown_arm =
                        quote!(_ => Ok(Self::#ident(#s::UnknownVariant::new(key, value)?)),);
                    growth = quote!(Kept);
                    unknown_case = Some(ident);
                    continue;
                }
                let is_default = has_schema_word(&variant.attrs, "default");
                if is_default {
                    default = Some(ident);
                }
                let id = entry.id(&variant_name).expect("every variant is numbered");
                let (key, critical, no_copy) = key(id, &variant.attrs);
                let within = format!("{type_name}::{ident}");
                let shape = match &variant.fields {
                    Fields::Unit => {
                        encode_arms.push(quote!(Self::#ident => { __w.empty(#key); Ok(()) }));
                        decode_arms.push(quote!(#id => Ok(Self::#ident),));
                        examples.push(quote!(__all.push(Self::#ident);));
                        quote!(#s::Shape::Unit)
                    }
                    Fields::Unnamed(fields) => {
                        let inner = &fields.unnamed[0].ty;
                        // `#[schema(with = Via)]` on the held value: written as `Via`.
                        let via = schema_with(&fields.unnamed[0].attrs);
                        let wire = via.as_ref().unwrap_or(inner);
                        checks.holds(wire, &within);
                        match &via {
                            Some(via) => {
                                encode_arms.push(quote! {
                                    Self::#ident(held) => __w.field(#key, &<#via as #s::Via<#inner>>::to(held)?),
                                });
                                decode_arms.push(quote! {
                                    #id => Ok(Self::#ident(
                                        <#via as #s::Decode<#de>>::decode(value)
                                            .and_then(<#via as #s::Via<#inner>>::into_value)
                                            .map_err(|error| error.within(#within))?,
                                    )),
                                });
                                examples.push(quote! {
                                    if let Some(held) = <#via as #s::Via<#inner>>::via_examples(depth)
                                        .into_iter()
                                        .find_map(|held| <#via as #s::Via<#inner>>::into_value(held).ok())
                                    {
                                        __all.push(Self::#ident(held));
                                    }
                                });
                            }
                            None => {
                                encode_arms
                                    .push(quote!(Self::#ident(held) => __w.field(#key, held),));
                                decode_arms.push(quote! {
                                    #id => Ok(Self::#ident(
                                        <#inner as #s::Decode<#de>>::decode(value)
                                            .map_err(|error| error.within(#within))?,
                                    )),
                                });
                                examples.push(quote! {
                                    if let Some(held) = #s::example::<#inner>(depth) {
                                        __all.push(Self::#ident(held));
                                    }
                                });
                            }
                        }
                        quote!(<#wire as #s::Encode>::describe(d))
                    }
                    Fields::Named(fields) => {
                        let nested = entry_named(&entries, &format!("{type_name}#{ident}"));
                        let message = Message::new(fields, nested, &within, de, &mut checks);
                        let bindings = message.bindings();
                        let encode = message.encode(&quote!());
                        let decode = message.decode(&quote!(Self::#ident));
                        let definition = message.definition(nested);
                        let example = message.example(&quote!(Self::#ident));
                        encode_arms.push(quote! {
                            Self::#ident { #(#bindings),* } => __w.message(#key, |__w| { #encode Ok(()) }),
                        });
                        decode_arms.push(quote! {
                            #id => { let mut reader = #s::Reader::of(value)?; #decode }
                        });
                        examples.push(quote!(__all.extend(#example);));
                        quote! {
                            d.define(::std::format!("{}#{}", __path, #variant_name), |d| #definition)
                        }
                    }
                };
                let default_bytes = if is_default {
                    quote!(Some(::std::vec::Vec::new()))
                } else {
                    quote!(None)
                };
                variants.push(quote! {
                    #s::Member::new(#id, #variant_name, #shape)
                        .flagged(#critical, #no_copy)
                        .with_default(#default_bytes)
                });
            }
            variants.extend(retired(entry));
            // A retired variant is one the enum knows of, even when it was must-understand:
            // data written before it was retired still holds it.
            let retired_variants = retired_ids(entry);
            if !retired_variants.is_empty() {
                decode_arms.push(match unknown_case {
                    Some(case) => quote! {
                        #(#retired_variants)|* => Ok(Self::#case(#s::UnknownVariant::retired(key, value)?)),
                    },
                    None => quote! {
                        #(#retired_variants)|* => Err(#s::Error::new(#s::ErrorKind::UnknownVariant(key.id))),
                    },
                });
            }
            let (optional, absent, is_absent) = match default {
                Some(ident) => (
                    quote!(true),
                    quote!(Some(Self::#ident)),
                    quote!(matches!(self, Self::#ident)),
                ),
                None => (quote!(false), quote!(None), quote!(false)),
            };
            Body {
                wire: quote!(#s::Wire::Message),
                encode: quote!(match self { #(#encode_arms)* }),
                extra_encode: quote!(fn is_absent(&self) -> bool { #is_absent }),
                describe: quote! {
                    #path
                    d.define(__path.clone(), |d| {
                        let mut variants: ::std::vec::Vec<#s::Member> = ::std::vec![#(#variants),*];
                        variants.sort_by_key(|variant| variant.id);
                        #s::Definition::Enum { growth: #s::Growth::#growth, variants }
                    })
                },
                examples: quote! {
                    let mut __all = ::std::vec::Vec::new();
                    #(#examples)*
                    __all
                },
                decode: quote! {
                    let (key, value) = #s::variant(value)?;
                    match key.id {
                        #(#decode_arms)*
                        #unknown_arm
                    }
                },
                extra_decode: quote! {
                    const OPTIONAL: bool = #optional;
                    fn absent() -> ::std::option::Option<Self> { #absent }
                },
            }
        }
        Data::Union(_) => unreachable!("describe refuses unions"),
    };
    let Body {
        wire,
        encode: encode_body,
        extra_encode,
        describe,
        examples,
        decode: decode_body,
        extra_decode,
    } = body;
    let holds_checks = &checks.holds;
    let optional_checks = checks
        .optional
        .iter()
        .map(|(ty, message)| quote!(assert!(<#ty as #s::Decode<#de>>::OPTIONAL, #message);));
    let lifetime = input.generics.lifetimes().next().map(|_| quote!(<'static>));
    // A type with no type parameters is checked wherever it is defined; a generic one where it
    // is used, as each use may hold different types.
    let forced = if generics.generic {
        quote!()
    } else {
        quote! {
            const _: () = <#name #lifetime as #s::Encode>::SCHEMA_CHECKS;
            const _: () = <#name #lifetime as #s::Decode<'static>>::SCHEMA_CHECKS;
        }
    };
    let frozen_test = if frozen && !generics.generic {
        let recorded = match read_beside(FROZEN_FILE)
            .map_err(|error| vec![error])?
            .and_then(|text| frozen_record(&text, &type_name))
        {
            Some(record) => quote!(Some(#record)),
            None => quote!(None),
        };
        let locked = locked_frozen(&lock, &type_name);
        let test = format_ident!("schema_frozen_{}", name);
        quote! {
            #[cfg(test)]
            #[test]
            #[allow(non_snake_case)]
            fn #test() {
                #s::frozen::check::<#name #lifetime>(#locked, #recorded);
            }
        }
    } else {
        quote!()
    };
    Ok(quote! {
        impl #encode_impl #s::Encode for #ty #encode_where {
            const WIRE: #s::Wire = #wire;
            const FROZEN: bool = #frozen #(&& <#parameters as #s::Encode>::FROZEN)*;
            const GROWS: bool = #grows #(|| <#parameters as #s::Encode>::GROWS)*;
            const SCHEMA_CHECKS: () = { #(#holds_checks)* };
            fn encode(&self, __w: &mut #s::Writer) -> ::std::result::Result<(), #s::Error> {
                let () = <Self as #s::Encode>::SCHEMA_CHECKS;
                #encode_body
            }
            fn describe(d: &mut #s::Describer) -> #s::Shape {
                let () = <Self as #s::Encode>::SCHEMA_CHECKS;
                #describe
            }
            fn examples(depth: u32) -> ::std::vec::Vec<Self> {
                #s::examples_within(|| { #examples })
            }
            #extra_encode
        }
        impl #decode_impl #s::Decode<#de> for #ty #decode_where {
            const SCHEMA_CHECKS: () = { #(#optional_checks)* };
            fn decode(value: #s::Value<#de>) -> ::std::result::Result<Self, #s::Error> {
                let () = <Self as #s::Decode<#de>>::SCHEMA_CHECKS;
                #decode_body
            }
            #extra_decode
        }
        #forced
        #frozen_test
        #mirrored
    })
}

/// `Via` for the type a `#[schema(mirrors = Of)]` one is written in the place of. Naming every
/// member, so that one `Of` gains does not compile until the mirror says what becomes of it.
fn mirrored(input: &DeriveInput) -> Result<TokenStream, String> {
    let Some(of) = schema_value(&input.attrs, "mirrors") else {
        return Ok(quote!());
    };
    let name = &input.ident;
    let refused = || {
        format!(
            "{name}: a mirror is a struct with named fields, or an enum whose variants hold one value or none"
        )
    };
    let (to, into_value) = match &input.data {
        Data::Struct(data) => {
            let Fields::Named(fields) = &data.fields else {
                return Err(refused());
            };
            let field = fields.named.iter().map(|field| &field.ident);
            let fields = quote!({ #(#field),* });
            (
                quote!(let #of #fields = ::std::clone::Clone::clone(value); Ok(Self #fields)),
                quote!(let Self #fields = self; Ok(#of #fields)),
            )
        }
        Data::Enum(data) => {
            let variants = (data.variants.iter())
                .map(|variant| {
                    let ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unit => Ok(quote!(#ident)),
                        Fields::Unnamed(_) => Ok(quote!(#ident(held))),
                        Fields::Named(_) => Err(refused()),
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;
            (
                quote!(Ok(match ::std::clone::Clone::clone(value) { #(#of::#variants => Self::#variants,)* })),
                quote!(Ok(match self { #(Self::#variants => #of::#variants,)* })),
            )
        }
        Data::Union(_) => return Err(refused()),
    };
    let s = quote!(::be_wasm_schema);
    Ok(quote! {
        impl #s::Via<#of> for #name {
            fn to(value: &#of) -> ::std::result::Result<Self, #s::Error> { #to }
            fn into_value(self) -> ::std::result::Result<#of, #s::Error> { #into_value }
        }
    })
}

fn entry<'a>(entries: &'a [(Described, Entry)], name: &str) -> &'a Entry {
    &entries
        .iter()
        .find(|(described, _)| described.name == name)
        .expect("describe gives an entry for the type and each struct variant")
        .1
}

fn entry_named<'a>(entries: &'a [(Described, Entry)], name: &str) -> &'a Entry {
    entry(entries, name)
}

/// The members `entry` retired, for the descriptor.
fn retired(entry: &Entry) -> Vec<TokenStream> {
    entry
        .retired()
        .map(|member| {
            let (id, name) = (member.id, &member.name);
            quote!(::be_wasm_schema::Member::retired(#id, #name))
        })
        .collect()
}

/// The ids of the members `entry` retired, which decoding skips: data written before they were
/// retired still holds them, even those that were must-understand.
fn retired_ids(entry: &Entry) -> Vec<u32> {
    entry.retired().map(|member| member.id).collect()
}

/// The key a member is written with, flagged as its attributes say, and the flags.
fn key(id: u32, attributes: &[syn::Attribute]) -> (TokenStream, bool, bool) {
    let critical = has_schema_word(attributes, "critical");
    let no_copy = has_schema_word(attributes, "no_copy");
    (
        quote!(::be_wasm_schema::Key::flagged(#id, #critical, #no_copy)),
        critical,
        no_copy,
    )
}

/// The compile-time checks a type's impls force.
#[derive(Default)]
struct Checks {
    /// Whether the type is `#[schema(frozen)]`, and `#[schema(grows)]`.
    frozen: bool,
    grows: bool,
    /// Asserting each type a frozen type holds is frozen, and that none it holds grows unless it
    /// is marked so, or is generic over one that is.
    holds: Vec<TokenStream>,
    /// Each field added to a frozen type after freezing, with no default of its own, and the
    /// message if it does not decode when missing.
    optional: Vec<(syn::Type, String)>,
}

impl Checks {
    /// What `of`, a member of the type or the type itself, may hold: `ty`, as it is written.
    fn holds(&mut self, ty: &syn::Type, of: &str) {
        let shown = be_wasm_schema_lock::shape_of(ty);
        if !self.frozen {
            return;
        }
        let message = format!(
            "{of} is frozen, so everything it holds is too, and {shown} is not: mark it #[schema(frozen)]"
        );
        self.holds.push(quote! {
            assert!(
                <#ty as ::be_wasm_schema::Encode>::FROZEN
                    || !<Self as ::be_wasm_schema::Encode>::FROZEN,
                #message
            );
        });
        if !self.grows {
            let message = format!(
                "{of} holds {shown}, which may gain variants this build refuses, and is refused with it: mark its type #[schema(grows)] too, if whatever holds that keeps a value it cannot read (a model's register or map entry, signed bytes) or makes it again"
            );
            self.holds.push(quote! {
                assert!(
                    !<#ty as ::be_wasm_schema::Encode>::GROWS
                        || <Self as ::be_wasm_schema::Encode>::GROWS,
                    #message
                );
            });
        }
    }
}

struct Field<'a> {
    ident: &'a Ident,
    ty: &'a syn::Type,
    /// `#[schema(with = ...)]`: the type it is written as.
    via: Option<syn::Type>,
    id: u32,
    key: TokenStream,
    critical: bool,
    no_copy: bool,
    default: Option<syn::Expr>,
    slot: Ident,
    name: String,
}

impl Field<'_> {
    /// The type written: the field's, or the one it is written as.
    fn wire_ty(&self) -> &syn::Type {
        self.via.as_ref().unwrap_or(self.ty)
    }

    /// `value` (a `Value` or an `Option<Value>`) decoded as the field, by `decode`, then
    /// converted when it is written as another type.
    fn decoded(&self, decode: TokenStream) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        match &self.via {
            Some(via) => {
                let ty = self.ty;
                quote!((#decode).and_then(<#via as #s::Via<#ty>>::into_value))
            }
            None => decode,
        }
    }
}

/// The named fields of a struct or struct variant, by id.
struct Message<'a> {
    fields: Vec<Field<'a>>,
    /// The ids the lockfile retired, skipped when read.
    retired: Vec<u32>,
    unknown: Option<&'a Ident>,
    de: Lifetime,
}

impl<'a> Message<'a> {
    fn new(
        named: &'a FieldsNamed,
        entry: &Entry,
        of: &str,
        de: &Lifetime,
        checks: &mut Checks,
    ) -> Self {
        let mut fields = Vec::new();
        let mut unknown = None;
        for field in &named.named {
            let ident = field.ident.as_ref().expect("named fields");
            if has_schema_word(&field.attrs, "unknown") {
                unknown = Some(ident);
                continue;
            }
            let id = entry
                .id(&ident.to_string())
                .expect("every field is numbered");
            let default = schema_default(&field.attrs);
            let via = schema_with(&field.attrs);
            let wire_ty: &syn::Type = via.as_ref().unwrap_or(&field.ty);
            checks.holds(wire_ty, &format!("{of}.{ident}"));
            if default.is_none() && entry.frozen_from.is_some_and(|from| id >= from) {
                checks.optional.push((
                    wire_ty.clone(),
                    format!(
                        "{of}.{ident} was added to a frozen type, so it must decode when missing: make it an Option, a collection, a number, a string or another type with a default, or give it #[schema(default = ...)]"
                    ),
                ));
            }
            let (key, critical, no_copy) = key(id, &field.attrs);
            fields.push(Field {
                ident,
                ty: &field.ty,
                via,
                id,
                key,
                critical,
                no_copy,
                default,
                slot: format_ident!("__field_{}", id),
                name: format!("{of}.{ident}"),
            });
        }
        fields.sort_by_key(|field| field.id);
        Message {
            fields,
            retired: retired_ids(entry),
            unknown,
            de: de.clone(),
        }
    }

    fn bindings(&self) -> Vec<TokenStream> {
        self.fields
            .iter()
            .map(|field| field.ident)
            .chain(self.unknown)
            .map(|ident| quote!(#ident))
            .collect()
    }

    /// Writes the fields by id, from `self.` (`access`) or from bindings (empty `access`),
    /// with the kept unknown fields among them, to `__w`, a name no field has.
    fn encode(&self, access: &TokenStream) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let writes = self.fields.iter().map(|field| {
            let (ident, id, key, ty) = (field.ident, field.id, &field.key, field.ty);
            let value = if access.is_empty() {
                quote!(#ident)
            } else {
                quote!(&#access #ident)
            };
            let write = match (&field.via, &field.default) {
                (Some(via), _) => quote! {
                    #s::Encode::encode_field(&<#via as #s::Via<#ty>>::to(#value)?, #key, __w)?;
                },
                (None, Some(default)) => quote! {
                    if !::core::cmp::PartialEq::eq(#value, &(#default)) {
                        __w.field(#key, #value)?;
                    }
                },
                (None, None) => quote!(#s::Encode::encode_field(#value, #key, __w)?;),
            };
            match self.unknown {
                Some(unknown) => quote! {
                    #access #unknown.write_below(#id, &mut __next, __w)?;
                    #write
                },
                None => write,
            }
        });
        match self.unknown {
            Some(unknown) => quote! {
                let mut __next = 0usize;
                #(#writes)*
                #access #unknown.write_below(u32::MAX, &mut __next, __w)?;
            },
            None => quote!(#(#writes)*),
        }
    }

    /// Reads `reader`, inside the message, into `path { fields }`.
    fn decode(&self, path: &TokenStream) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let de = &self.de;
        let slots = self.fields.iter().map(|field| &field.slot);
        let arms = self.fields.iter().map(|field| {
            let (id, slot) = (field.id, &field.slot);
            quote!(#id => #s::once(&mut #slot, #id, value)?,)
        });
        let retired = &self.retired;
        let skipped = (!retired.is_empty()).then(|| quote!(#(#retired)|* => {}));
        let other = match self.unknown {
            Some(_) => quote!(_ => __unknown.keep(key, value)?,),
            None => quote!(_ => { #s::understood(key)?; }),
        };
        let values = self.fields.iter().map(|field| {
            let (ident, slot, name) = (field.ident, &field.slot, &field.name);
            let ty = field.wire_ty();
            match &field.default {
                Some(default) => quote! {
                    #ident: match #slot {
                        Some(value) => <#ty as #s::Decode<#de>>::decode(value)
                            .map_err(|error| error.within(#name))?,
                        None => #default,
                    },
                },
                None => {
                    let decoded =
                        field.decoded(quote!(<#ty as #s::Decode<#de>>::decode_field(#slot)));
                    quote!(#ident: #decoded.map_err(|error| error.within(#name))?,)
                }
            }
        });
        let unknown = self.unknown.map(|ident| quote!(#ident: __unknown,));
        let keeper = self
            .unknown
            .map(|_| quote!(let mut __unknown = #s::Unknown::default();));
        quote! {
            #(let mut #slots: ::std::option::Option<#s::Value<#de>> = None;)*
            #keeper
            while !reader.is_empty() {
                let (key, value) = reader.field()?;
                match key.id {
                    #(#arms)*
                    #skipped
                    #other
                }
            }
            Ok(#path { #(#values)* #unknown })
        }
    }

    fn absent(&self, path: &TokenStream) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let de = &self.de;
        let values = self.fields.iter().map(|field| {
            let ident = field.ident;
            let ty = field.wire_ty();
            match &field.default {
                Some(default) => quote!(#ident: #default,),
                None => {
                    let decoded = field.decoded(quote! {
                        <#ty as #s::Decode<#de>>::absent().ok_or(#s::Error::new(#s::ErrorKind::Missing))
                    });
                    quote!(#ident: #decoded.ok()?,)
                }
            }
        });
        let unknown = self
            .unknown
            .map(|ident| quote!(#ident: ::std::default::Default::default(),));
        quote!(Some(#path { #(#values)* #unknown }))
    }

    fn optional(&self) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let de = &self.de;
        let each = self
            .fields
            .iter()
            .filter(|field| field.default.is_none())
            .map(|field| {
                let ty = field.wire_ty();
                quote!(<#ty as #s::Decode<#de>>::OPTIONAL)
            });
        quote!(true #(&& #each)*)
    }

    /// The `Definition` of its descriptor, its retired members among the fields.
    fn definition(&self, entry: &Entry) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let keeps_unknown = self.unknown.is_some();
        let mut members: Vec<TokenStream> = self
            .fields
            .iter()
            .map(|field| {
                let (id, name, critical, no_copy) = (
                    field.id,
                    field.ident.to_string(),
                    field.critical,
                    field.no_copy,
                );
                let wire_ty = field.wire_ty();
                let default = match &field.default {
                    Some(default) => {
                        let ty = field.ty;
                        quote! {
                            Some(#s::encode::<#ty>(&(#default)).expect("a field's default encodes"))
                        }
                    }
                    None => quote!(None),
                };
                quote! {
                    #s::Member::new(#id, #name, <#wire_ty as #s::Encode>::describe(d))
                        .flagged(#critical, #no_copy)
                        .with_default(#default)
                }
            })
            .collect();
        members.extend(retired(entry));
        quote! {{
            let mut fields: ::std::vec::Vec<#s::Member> = ::std::vec![#(#members),*];
            fields.sort_by_key(|field| field.id);
            #s::Definition::Struct { keeps_unknown: #keeps_unknown, fields }
        }}
    }

    /// An `Option` of a value of `path { fields }`, each field its type's first example.
    fn example(&self, path: &TokenStream) -> TokenStream {
        let s = quote!(::be_wasm_schema);
        let values = self.fields.iter().map(|field| {
            let ident = field.ident;
            match &field.via {
                Some(via) => {
                    let ty = field.ty;
                    quote! {
                        #ident: <#via as #s::Via<#ty>>::via_examples(depth)
                            .into_iter()
                            .find_map(|held| <#via as #s::Via<#ty>>::into_value(held).ok())?,
                    }
                }
                None => quote!(#ident: #s::example(depth)?,),
            }
        });
        let unknown = self
            .unknown
            .map(|ident| quote!(#ident: ::std::default::Default::default(),));
        quote!((|| Some(#path { #(#values)* #unknown }))())
    }
}
