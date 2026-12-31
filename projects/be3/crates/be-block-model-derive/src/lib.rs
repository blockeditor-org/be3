//! `#[derive(Model)]`: a struct whose fields merge on their own, each field's id from the
//! crate's `schema.lock` as `#[derive(Schema)]`'s are, and the type's be-wasm-schema `Encode` and
//! `Decode`, through the tree (be-block-model's schema.rs). A field marked `#[schema(unknown)]`, an
//! `Option<Misread>`, is not stored: it says why this build does not read all the object holds, if
//! it does not, so that it takes no change (`Tree::misread`).

use be_wasm_schema_lock::{
    FROZEN_FILE, Lock, frozen_record, has_schema_word, locked_frozen, numbered,
};
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, parse_macro_input};

#[proc_macro_derive(Model, attributes(model, schema))]
pub fn derive_model(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match derive(&input) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Whether a field is marked `#[model(merge_appends)]`.
fn merge_appends(field: &syn::Field) -> syn::Result<bool> {
    let mut found = false;
    for attribute in &field.attrs {
        if attribute.path().is_ident("model") {
            attribute.parse_nested_meta(|meta| {
                if !meta.path.is_ident("merge_appends") {
                    return Err(meta.error("expected merge_appends"));
                }
                found = true;
                Ok(())
            })?;
        }
    }
    Ok(found)
}

fn derive(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let refused = |error: String| syn::Error::new_spanned(name, error);
    let mut fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => named.named.iter().collect::<Vec<_>>(),
            Fields::Unit => Vec::new(),
            Fields::Unnamed(_) => return Err(refused("a model's fields must be named".to_owned())),
        },
        _ => return Err(refused("a model is a struct".to_owned())),
    };
    // `#[schema(unknown)]`: why this build does not read all of the object, not stored.
    let unknown = (fields.iter())
        .position(|field| has_schema_word(&field.attrs, "unknown"))
        .map(|at| fields.remove(at).ident.clone());
    let read_unknown = unknown
        .as_ref()
        .map(|ident| quote!(#ident: tree.misread(id),));
    let example_unknown = unknown.map(|ident| quote!(#ident: ::std::option::Option::None,));
    if !input.generics.params.is_empty() {
        return Err(refused("a model has no parameters".to_owned()));
    }
    if fields.len() > usize::from(u16::MAX) {
        return Err(refused("a model has too many fields".to_owned()));
    }
    let beside = |file| be_wasm_schema_lock::read_beside(file).map_err(refused);
    let lock = match beside(be_wasm_schema_lock::FILE)? {
        Some(text) => Lock::parse(&text).map_err(refused)?,
        None => Lock::default(),
    };
    let entries = numbered(input, &lock).map_err(|errors| refused(errors.join("\n")))?;
    let (described, entry) = &entries[0];
    let frozen = described.frozen;

    let idents: Vec<_> = fields
        .iter()
        .map(|field| field.ident.clone().expect("named fields have names"))
        .collect();
    let types: Vec<_> = fields.iter().map(|field| &field.ty).collect();
    let indices: Vec<u16> = (0..fields.len())
        .map(|index| u16::try_from(index).expect("the field count was checked"))
        .collect();
    let positions: Vec<usize> = (0..fields.len()).collect();
    let constants: Vec<_> = idents
        .iter()
        .map(|ident| format_ident!("{}", ident.to_string().to_uppercase()))
        .collect();
    let mut properties = Vec::new();
    let mut members = Vec::new();
    let mut checks = Vec::new();
    for ((field, ident), ty) in fields.iter().zip(&idents).zip(&types) {
        for word in ["default", "with", "no_copy"] {
            if has_schema_word(&field.attrs, word) {
                return Err(syn::Error::new_spanned(
                    field,
                    format!(
                        "a model's field takes no #[schema({word})]: its type says how it is written"
                    ),
                ));
            }
        }
        let stored_name = ident.to_string();
        let id = entry.id(&stored_name).expect("every field is numbered");
        let critical = has_schema_word(&field.attrs, "critical");
        let merge_appends = merge_appends(field)?;
        if merge_appends {
            checks.push(quote! {
                fn merges_appends<T: ::be_block_model::MergesAppends>() {}
                merges_appends::<#ty>();
            });
        }
        properties.push(quote! {
            ::be_block_model::Property {
                id: #id,
                critical: #critical,
                merge_appends: #merge_appends,
                shape: <#ty as ::be_block_model::Field>::shape(),
            }
        });
        members.push(quote! {
            s::Member::new(#id, #stored_name, ::be_block_model::schema::describe::<#ty>(d))
                .flagged(#critical, false)
                .with_default(<#ty as ::be_block_model::Field>::unset())
        });
    }
    let retired_ids: Vec<u32> = entry.retired().map(|member| member.id).collect();
    let retired_names: Vec<&String> = entry.retired().map(|member| &member.name).collect();
    let type_name = name.to_string();
    let kept_checks = idents.iter().zip(&types).map(|(ident, ty)| {
        let message = format!(
            "{type_name}.{ident} drops what it cannot read, so it holds no type that is #[schema(grows)]: hold it in a register, or as a map's value"
        );
        quote!(assert!(!<#ty as ::be_block_model::Field>::DROPS, #message);)
    });
    let frozen_checks = frozen.then(|| {
        let message = format!(
            "{type_name} is frozen, so everything it holds is too: mark it #[schema(frozen)]"
        );
        quote! {
            #(assert!(
                <<#types as ::be_block_model::Field>::Stored as s::Encode>::FROZEN,
                #message
            );)*
        }
    });
    let frozen_test = match frozen {
        true => {
            let recorded =
                match beside(FROZEN_FILE)?.and_then(|text| frozen_record(&text, &type_name)) {
                    Some(record) => quote!(Some(#record)),
                    None => quote!(None),
                };
            let locked = locked_frozen(&lock, &type_name);
            let test = format_ident!("schema_frozen_{}", name);
            // Beside the type: a test within an item of another is never run.
            Some(quote! {
                #[cfg(test)]
                #[test]
                #[allow(non_snake_case)]
                fn #test() {
                    ::be_block_model::schema::be_wasm_schema::frozen::check::<#name>(#locked, #recorded);
                }
            })
        }
        false => None,
    };

    Ok(quote! {
        impl ::be_block_model::Model for #name {
            fn blank() -> ::std::vec::Vec<::be_block_model::Value> {
                ::std::vec![#(<#types as ::be_block_model::Field>::blank()),*]
            }

            fn read(reading: ::be_block_model::Reading<'_>, id: ::be_block_model::ObjectId) -> Self {
                let tree = reading.tree();
                let fields = tree.fields(id);
                let _ = fields;
                Self {
                    #(#idents: <#types as ::be_block_model::Field>::read(reading, &::be_block_model::Fields::read_as::<#types>(fields, #positions)),)*
                    #read_unknown
                }
            }

            fn reread(self, reading: ::be_block_model::Reading<'_>, id: ::be_block_model::ObjectId) -> Self {
                let tree = reading.tree();
                let fields = tree.fields(id);
                let _ = fields;
                Self {
                    #(#idents: <#types as ::be_block_model::Field>::reread(self.#idents, reading, &::be_block_model::Fields::read_as::<#types>(fields, #positions)),)*
                    #read_unknown
                }
            }

            fn write(
                &self,
                id: ::be_block_model::ObjectId,
                parent: ::std::option::Option<::be_block_model::Place>,
                out: &mut ::std::vec::Vec<(::be_block_model::ObjectId, ::be_block_model::Object)>,
            ) {
                let slot = out.len();
                out.push((id, ::be_block_model::Object::new(parent, ::std::vec::Vec::new())));
                let fields = ::std::vec![
                    #(<#types as ::be_block_model::Field>::write(&self.#idents, id, #indices, out)),*
                ];
                out[slot].1 = ::be_block_model::Object::new(parent, fields);
            }

            fn kind() -> ::be_block_model::Kind {
                #({ #checks })*
                ::be_block_model::Kind {
                    name: ::core::concat!(::core::module_path!(), "::", #type_name),
                    blank: <Self as ::be_block_model::Model>::blank,
                    properties: ::std::vec![#(#properties),*],
                    retired: ::std::vec![#(#retired_ids),*],
                }
            }
        }

        const _: () = {
            use ::be_block_model::schema::be_wasm_schema as s;

            #(#kept_checks)*
            #frozen_checks

            impl s::Encode for #name {
                const WIRE: s::Wire = s::Wire::Message;
                const FROZEN: bool = #frozen;

                fn encode(&self, w: &mut s::Writer) -> ::std::result::Result<(), s::Error> {
                    ::be_block_model::schema::encode(self, w)
                }

                fn describe(d: &mut s::Describer) -> s::Shape {
                    let path = s::Describer::path(::core::module_path!(), #type_name, &[]);
                    d.define(path, |d| {
                        let _ = &d;
                        s::Definition::Struct {
                            keeps_unknown: true,
                            fields: {
                                let mut fields: ::std::vec::Vec<s::Member> = ::std::vec![
                                    #(#members,)*
                                    #(s::Member::retired(#retired_ids, #retired_names),)*
                                ];
                                fields.sort_by_key(|field| field.id);
                                fields
                            },
                        }
                    })
                }

                fn examples(depth: u32) -> ::std::vec::Vec<Self> {
                    let _ = depth;
                    s::examples_within(|| {
                        ::std::vec![::be_block_model::schema::as_read(Self {
                            #(#idents: ::be_block_model::schema::example::<#types>(depth),)*
                            #example_unknown
                        })]
                    })
                }
            }

            impl<'de> s::Decode<'de> for #name {
                fn decode(value: s::Value<'de>) -> ::std::result::Result<Self, s::Error> {
                    ::be_block_model::schema::decode(value)
                }
            }

        };

        #frozen_test

        impl #name {
            #(
                pub const #constants: ::be_block_model::FieldRef<Self, #types> =
                    ::be_block_model::FieldRef::new(#indices);
            )*
        }
    })
}
