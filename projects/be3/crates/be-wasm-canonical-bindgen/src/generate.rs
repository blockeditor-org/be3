use std::collections::BTreeMap;
use std::path::Path;

use heck::{ToSnakeCase, ToUpperCamelCase};
use proc_macro2::{Ident, Literal, Punct, Spacing, TokenStream};
use quote::{format_ident, quote};
use wit_parser::abi::{AbiVariant, WasmType};
use wit_parser::{
    Function, FunctionKind, Handle, InterfaceId, Resolve, SizeAlign, Type, TypeDefKind, TypeId,
    TypeOwner, WorldId, WorldItem,
};

use crate::world::{Wit, waits};

type Generated<T> = Result<T, String>;

pub(crate) fn generate(
    wit: &Wit,
    root: &syn::Path,
    within: &Ident,
    directory: &Path,
) -> Generated<TokenStream> {
    let (resolve, world) = wit.read(directory)?;
    let mut sizes = SizeAlign::default();
    sizes
        .fill(&resolve, world)
        .map_err(|error| format!("{error:#}"))?;
    let interfaces: Vec<InterfaceId> = resolve.worlds[world]
        .imports
        .values()
        .filter_map(|item| match item {
            WorldItem::Interface { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let resources = interfaces
        .iter()
        .flat_map(|interface| resolve.interfaces[*interface].types.values())
        .filter(|id| matches!(resolve.types[**id].kind, TypeDefKind::Resource))
        .zip(0..)
        .map(|(id, kind)| (*id, kind))
        .collect();
    let generator = Generator {
        resolve: &resolve,
        world,
        sizes,
        within,
        resources,
    };
    let (mut modules, mut lifts, mut lowers, mut glue, mut listed) = (
        TokenStream::new(),
        TokenStream::new(),
        TokenStream::new(),
        TokenStream::new(),
        TokenStream::new(),
    );
    for interface in interfaces {
        let module = generator.module(interface);
        let id = resolve.id_of(interface).ok_or("an interface has no name")?;
        let (mut types, mut shared) = (TokenStream::new(), Vec::new());
        for id in resolve.interfaces[interface].types.values() {
            types.extend(generator.define(*id, &mut shared)?);
            lifts.extend(generator.lifts(*id)?);
            lowers.extend(generator.lowers(*id)?);
        }
        let (mut methods, mut names) = (TokenStream::new(), TokenStream::new());
        for function in resolve.interfaces[interface].functions.values() {
            if waits(&resolve, function) {
                continue;
            }
            let import = generator
                .import(&id, &module, function)
                .map_err(|error| format!("{id} {}: {error}", function.name))?;
            methods.extend(import.method);
            names.extend(import.named);
            glue.extend(import.glue);
            listed.extend(import.listed);
        }
        for resource in resolve.interfaces[interface].types.values() {
            if let Some(kind) = generator.resources.get(resource) {
                let import = generator.dropping(&id, &module, *resource, *kind);
                methods.extend(import.method);
                names.extend(import.named);
                glue.extend(import.glue);
                listed.extend(import.listed);
            }
        }
        modules.extend(quote! {
            pub mod #module {
                pub use #root::#module::{#(#shared),*};
                #types
                /// The module a guest imports these functions from.
                pub const MODULE: &str = #id;

                /// The names they have there.
                #[allow(dead_code)]
                pub mod names {
                    #names
                }

                pub trait Host {
                    #methods
                }
            }
        });
    }
    let exports = generator.exports()?;
    let lister = format_ident!("{}_imports", wit.world.to_snake_case());
    let dollar = Punct::new('$', Spacing::Alone);
    Ok(quote! {
        #modules

        mod lift {
            #lifts
        }

        mod lower {
            #lowers
        }

        pub mod glue {
            #glue
        }

        #exports

        #[macro_export]
        macro_rules! #lister {
            (#dollar callback:ident) => {
                #dollar callback! { #listed }
            };
        }
    })
}

struct Generator<'a> {
    resolve: &'a Resolve,
    world: WorldId,
    sizes: SizeAlign,
    /// The module the host's side is generated in, at its crate's root.
    within: &'a Ident,
    /// Each resource the world imports, with the number a guest's `Handles` tell its type by.
    resources: BTreeMap<TypeId, u32>,
}

/// One import: its method of the `Host`, its glue and its line of the listing.
struct Import {
    method: TokenStream,
    /// The constant that is its name.
    named: TokenStream,
    glue: TokenStream,
    listed: TokenStream,
}

/// Where a value is lifted from.
#[derive(Clone, Copy)]
enum From {
    /// The core values from this one on, in `flat`.
    Flat(usize),
    /// This many bytes into `bytes`.
    Memory(usize),
}

impl From {
    /// The first core value or byte, as a `$ty`.
    fn number(self, ty: TokenStream) -> TokenStream {
        match self {
            From::Flat(index) => quote! { (flat[#index] as #ty) },
            From::Memory(offset) => {
                quote! { <#ty>::from_le_bytes(::be_wasm_canonical::at(bytes, #offset)) }
            }
        }
    }

    /// The case of a variant whose discriminant takes `size` bytes in memory.
    fn case(self, size: usize) -> Generated<TokenStream> {
        let ty = match (self, size) {
            (From::Flat(_), _) => quote! { u32 },
            _ => unsigned(size)?,
        };
        let number = self.number(ty);
        Ok(quote! { u32::from(#number) })
    }

    /// A pointer and a length.
    fn pair(self) -> (TokenStream, TokenStream) {
        let next = match self {
            From::Flat(index) => From::Flat(index + 1),
            From::Memory(offset) => From::Memory(offset + 4),
        };
        (self.number(quote! { u32 }), next.number(quote! { u32 }))
    }
}

/// A named type taken apart. An option and a result are variants too, which Rust has already.
enum Shape<'a> {
    Record(Vec<(Ident, &'a Type)>),
    Tuple(&'a [Type]),
    Variant {
        cases: Vec<(TokenStream, Option<&'a Type>)>,
        size: usize,
    },
    Flags(usize),
    List(&'a Type),
}

fn unsigned(size: usize) -> Generated<TokenStream> {
    match size {
        1 => Ok(quote! { u8 }),
        2 => Ok(quote! { u16 }),
        4 => Ok(quote! { u32 }),
        _ => Err(format!("a number of {size} bytes tells no cases or flags")),
    }
}

/// A WIT name in Rust, as wit-bindgen writes it.
fn field(name: &str) -> Ident {
    let name = name.to_snake_case();
    match syn::parse_str::<Ident>(&name) {
        Ok(name) => name,
        Err(_) => format_ident!("{name}_"),
    }
}

impl<'a> Generator<'a> {
    fn module(&self, interface: InterfaceId) -> Ident {
        let name = self.resolve.interfaces[interface].name.as_deref();
        field(name.unwrap_or("interface"))
    }

    /// What `ty` names, past aliases.
    fn target(&self, ty: &Type) -> Type {
        match ty {
            Type::Id(id) => match &self.resolve.types[*id].kind {
                TypeDefKind::Type(ty) => self.target(ty),
                _ => *ty,
            },
            _ => *ty,
        }
    }

    fn size(&self, ty: &Type) -> usize {
        self.sizes.size(ty).size_wasm32()
    }

    fn align(&self, ty: &Type) -> Literal {
        Literal::usize_unsuffixed(self.sizes.align(ty).align_wasm32())
    }

    /// The path of a named type, from beside its module.
    fn path(&self, id: TypeId) -> Generated<TokenStream> {
        let definition = &self.resolve.types[id];
        let (Some(name), TypeOwner::Interface(interface)) = (&definition.name, definition.owner)
        else {
            return Err("a type has no interface it is named in".to_owned());
        };
        let (module, name) = (
            self.module(interface),
            format_ident!("{}", name.to_upper_camel_case()),
        );
        Ok(quote! { super::#module::#name })
    }

    /// Whether `test` holds of `ty` or of any type in it.
    fn holds(&self, ty: &Type, test: &dyn Fn(&Type, Option<&TypeDefKind>) -> bool) -> bool {
        let Type::Id(id) = ty else {
            return test(ty, None);
        };
        let kind = &self.resolve.types[*id].kind;
        let within = |ty: &Type| self.holds(ty, test);
        test(ty, Some(kind))
            || match kind {
                TypeDefKind::Type(ty) | TypeDefKind::Option(ty) | TypeDefKind::List(ty) => {
                    within(ty)
                }
                TypeDefKind::Record(record) => record.fields.iter().any(|field| within(&field.ty)),
                TypeDefKind::Tuple(tuple) => tuple.types.iter().any(within),
                TypeDefKind::Variant(variant) => variant
                    .cases
                    .iter()
                    .any(|case| case.ty.as_ref().is_some_and(within)),
                TypeDefKind::Result(result) => {
                    [&result.ok, &result.err].into_iter().flatten().any(within)
                }
                _ => false,
            }
    }

    fn holds_handles(&self, ty: &Type) -> bool {
        self.holds(ty, &|_, kind| matches!(kind, Some(TypeDefKind::Handle(_))))
    }

    fn holds_lists(&self, ty: &Type) -> bool {
        self.holds(ty, &|ty, kind| {
            matches!(ty, Type::String) || matches!(kind, Some(TypeDefKind::List(_)))
        })
    }

    fn holds_borrows(&self, ty: &Type) -> bool {
        self.holds(ty, &|_, kind| {
            matches!(kind, Some(TypeDefKind::Handle(Handle::Borrow(_))))
        })
    }

    /// The type `ty` is in a host's hands.
    fn rust(&self, ty: &Type) -> Generated<TokenStream> {
        Ok(match self.target(ty) {
            Type::Bool => quote! { bool },
            Type::U8 => quote! { u8 },
            Type::U16 => quote! { u16 },
            Type::U32 => quote! { u32 },
            Type::U64 => quote! { u64 },
            Type::S8 => quote! { i8 },
            Type::S16 => quote! { i16 },
            Type::S32 => quote! { i32 },
            Type::S64 => quote! { i64 },
            Type::F32 => quote! { f32 },
            Type::F64 => quote! { f64 },
            Type::Char => quote! { char },
            Type::String => quote! { ::std::string::String },
            Type::ErrorContext => return Err("an error context is not generated".to_owned()),
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Handle(Handle::Own(id) | Handle::Borrow(id)) => self.resource(*id)?.0,
                TypeDefKind::List(ty) => {
                    let ty = self.rust(ty)?;
                    quote! { ::std::vec::Vec<#ty> }
                }
                TypeDefKind::Option(ty) => {
                    let ty = self.rust(ty)?;
                    quote! { ::core::option::Option<#ty> }
                }
                TypeDefKind::Result(result) => {
                    let ok = self.payload(&result.ok)?;
                    let err = self.payload(&result.err)?;
                    quote! { ::core::result::Result<#ok, #err> }
                }
                TypeDefKind::Tuple(tuple) => {
                    let types = tuple
                        .types
                        .iter()
                        .map(|ty| self.rust(ty))
                        .collect::<Generated<Vec<_>>>()?;
                    quote! { (#(#types,)*) }
                }
                _ => self.path(id)?,
            },
        })
    }

    fn payload(&self, ty: &Option<Type>) -> Generated<TokenStream> {
        ty.as_ref().map_or(Ok(quote! { () }), |ty| self.rust(ty))
    }

    /// A resource's path and number, past aliases.
    fn resource(&self, id: TypeId) -> Generated<(TokenStream, u32)> {
        match self.target(&Type::Id(id)) {
            Type::Id(id) => {
                let kind = self.resources.get(&id);
                let kind = kind.ok_or("a handle is to a resource of no interface it imports")?;
                Ok((self.path(id)?, *kind))
            }
            _ => Err("a handle is to no resource".to_owned()),
        }
    }

    fn shape(&self, id: TypeId) -> Generated<Shape<'a>> {
        let kind: &'a TypeDefKind = &self.resolve.types[id].kind;
        let camel = |name: &str| format_ident!("{}", name.to_upper_camel_case());
        Ok(match kind {
            TypeDefKind::Record(record) => Shape::Record(
                record
                    .fields
                    .iter()
                    .map(|field| (self::field(&field.name), &field.ty))
                    .collect(),
            ),
            TypeDefKind::Tuple(tuple) => Shape::Tuple(&tuple.types),
            TypeDefKind::List(ty) => Shape::List(ty),
            TypeDefKind::Flags(flags) => match (flags.flags.len(), self.size(&Type::Id(id))) {
                (1..=32, size) => Shape::Flags(size),
                (count, _) => return Err(format!("{count} flags are not generated")),
            },
            TypeDefKind::Variant(variant) => {
                let path = self.path(id)?;
                Shape::Variant {
                    cases: variant
                        .cases
                        .iter()
                        .map(|case| {
                            let name = camel(&case.name);
                            (quote! { #path::#name }, case.ty.as_ref())
                        })
                        .collect(),
                    size: discriminant(variant.cases.len()),
                }
            }
            TypeDefKind::Enum(names) => {
                let path = self.path(id)?;
                Shape::Variant {
                    cases: names
                        .cases
                        .iter()
                        .map(|case| {
                            let name = camel(&case.name);
                            (quote! { #path::#name }, None)
                        })
                        .collect(),
                    size: discriminant(names.cases.len()),
                }
            }
            TypeDefKind::Option(ty) => Shape::Variant {
                cases: vec![
                    (quote! { ::core::option::Option::None }, None),
                    (quote! { ::core::option::Option::Some }, Some(ty)),
                ],
                size: 1,
            },
            TypeDefKind::Result(result) => Shape::Variant {
                cases: vec![
                    (quote! { ::core::result::Result::Ok }, result.ok.as_ref()),
                    (quote! { ::core::result::Result::Err }, result.err.as_ref()),
                ],
                size: 1,
            },
            other => return Err(format!("a {} is not generated", other.as_str())),
        })
    }

    /// Where a variant's payload starts in its bytes.
    fn payload_offset(&self, cases: &[(TokenStream, Option<&Type>)], size: usize) -> usize {
        let align = cases
            .iter()
            .filter_map(|(_, ty)| *ty)
            .map(|ty| self.sizes.align(ty).align_wasm32())
            .max()
            .unwrap_or(1);
        size.next_multiple_of(align)
    }

    /// The offsets of a record's or tuple's fields in its bytes.
    fn offsets<'b>(&self, types: impl IntoIterator<Item = &'b Type>) -> Vec<usize> {
        self.sizes
            .field_offsets(types)
            .into_iter()
            .map(|(offset, _)| offset.size_wasm32())
            .collect()
    }

    /// How many core values `ty` flattens to.
    fn flat(&self, ty: &Type) -> Generated<usize> {
        let sum = |types: Vec<&Type>| {
            types
                .into_iter()
                .map(|ty| self.flat(ty))
                .sum::<Generated<usize>>()
        };
        Ok(match self.target(ty) {
            Type::String => 2,
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Handle(_) => 1,
                _ => match self.shape(id)? {
                    Shape::List(_) => 2,
                    Shape::Flags(_) => 1,
                    Shape::Record(fields) => sum(fields.iter().map(|(_, ty)| *ty).collect())?,
                    Shape::Tuple(types) => sum(types.iter().collect())?,
                    Shape::Variant { cases, .. } => {
                        let mut most = 0;
                        for (_, ty) in cases {
                            most = most.max(ty.map_or(Ok(0), |ty| self.flat(ty))?);
                        }
                        1 + most
                    }
                },
            },
            _ => 1,
        })
    }

    /// Where each of `types`, one after another, is lifted from.
    fn places(&self, types: &[&Type], from: From) -> Generated<Vec<From>> {
        Ok(match from {
            From::Memory(start) => self
                .offsets(types.iter().copied())
                .into_iter()
                .map(|offset| From::Memory(start + offset))
                .collect(),
            From::Flat(start) => {
                let mut next = start;
                let mut places = Vec::new();
                for ty in types {
                    places.push(From::Flat(next));
                    next += self.flat(ty)?;
                }
                places
            }
        })
    }

    /// The value of `ty` at `from`, in a function that has the `guest` and answers a trap.
    fn lift(&self, ty: &Type, from: From) -> Generated<TokenStream> {
        let number = |ty: TokenStream| from.number(ty);
        Ok(match self.target(ty) {
            Type::Bool => match from {
                From::Flat(_) => {
                    let number = number(quote! { u32 });
                    quote! { (#number != 0) }
                }
                From::Memory(offset) => quote! { (bytes[#offset] != 0) },
            },
            Type::U8 => number(quote! { u8 }),
            Type::U16 => number(quote! { u16 }),
            Type::U32 => number(quote! { u32 }),
            Type::U64 => number(quote! { u64 }),
            Type::S8 => number(quote! { i8 }),
            Type::S16 => number(quote! { i16 }),
            Type::S32 => number(quote! { i32 }),
            Type::S64 => number(quote! { i64 }),
            Type::F32 => {
                let bits = number(quote! { u32 });
                quote! { f32::from_bits(#bits) }
            }
            Type::F64 => {
                let bits = number(quote! { u64 });
                quote! { f64::from_bits(#bits) }
            }
            Type::Char => {
                let bits = number(quote! { u32 });
                quote! { ::be_wasm_canonical::char(#bits)? }
            }
            Type::String => {
                let (at, length) = from.pair();
                quote! { ::be_wasm_canonical::string(guest, #at, #length)? }
            }
            Type::ErrorContext => return Err("an error context is not generated".to_owned()),
            Type::Id(id) => {
                if let TypeDefKind::Handle(handle) = &self.resolve.types[id].kind {
                    let (id, take) = match handle {
                        Handle::Own(id) => (id, quote! { take }),
                        Handle::Borrow(id) => (id, quote! { object }),
                    };
                    let ((path, kind), handle) = (self.resource(*id)?, number(quote! { u32 }));
                    return Ok(quote! {
                        #path(::be_wasm_canonical::Guest::handles(guest).#take(#kind, #handle)?)
                    });
                }
                // A named type in memory has a function of its own.
                match (from, &self.resolve.types[id].name) {
                    (From::Memory(offset), Some(_)) => {
                        let (function, end) = (self.function(id), offset + self.size(ty));
                        quote! { super::lift::#function(guest, &bytes[#offset..#end])? }
                    }
                    _ => self.lift_shape(id, from)?,
                }
            }
        })
    }

    fn lift_shape(&self, id: TypeId, from: From) -> Generated<TokenStream> {
        Ok(match self.shape(id)? {
            Shape::Record(fields) => {
                let (path, types): (_, Vec<&Type>) =
                    (self.path(id)?, fields.iter().map(|(_, ty)| *ty).collect());
                let mut lifted = Vec::new();
                for ((name, ty), from) in fields.iter().zip(self.places(&types, from)?) {
                    let value = self.lift(ty, from)?;
                    lifted.push(quote! { #name: #value });
                }
                quote! { #path { #(#lifted),* } }
            }
            Shape::Tuple(types) => {
                let types: Vec<&Type> = types.iter().collect();
                let mut lifted = Vec::new();
                for (ty, from) in types.iter().zip(self.places(&types, from)?) {
                    lifted.push(self.lift(ty, from)?);
                }
                quote! { (#(#lifted,)*) }
            }
            Shape::Flags(size) => {
                let (path, bits) = (self.path(id)?, from.number(unsigned(size)?));
                quote! { #path::from_bits_truncate(#bits) }
            }
            Shape::Variant { cases, size } => {
                let payload = match from {
                    From::Flat(index) => From::Flat(index + 1),
                    From::Memory(offset) => {
                        From::Memory(offset + self.payload_offset(&cases, size))
                    }
                };
                let mut arms = TokenStream::new();
                for (index, (case, ty)) in (0u32..).zip(&cases) {
                    let index = Literal::u32_unsuffixed(index);
                    let value = match (ty, self.unit(id)) {
                        (Some(ty), _) => {
                            let value = self.lift(ty, payload)?;
                            quote! { #case(#value) }
                        }
                        (None, true) => quote! { #case(()) },
                        (None, false) => quote! { #case },
                    };
                    arms.extend(quote! { #index => #value, });
                }
                let (case, name) = (from.case(size)?, self.name(id));
                quote! {
                    match #case {
                        #arms
                        case => return Err(::be_wasm_canonical::no_case(#name, case)),
                    }
                }
            }
            Shape::List(ty) => {
                let (at, length) = from.pair();
                let (size, align) = (self.size(ty), self.align(ty));
                let read_size = Literal::usize_unsuffixed(size);
                let read = quote! {
                    ::be_wasm_canonical::list(guest, #at, #length, #read_size, #align)?
                };
                if self.target(ty) == Type::U8 {
                    return Ok(read);
                }
                let value = self.lift(ty, From::Memory(0))?;
                quote! {{
                    let read = #read;
                    let mut items = ::std::vec::Vec::with_capacity(read.len() / #size);
                    for bytes in read.chunks_exact(#size) {
                        items.push(#value);
                    }
                    items
                }}
            }
        })
    }

    /// Whether a case with no payload holds `()` in Rust, as a result's do.
    fn unit(&self, id: TypeId) -> bool {
        matches!(self.resolve.types[id].kind, TypeDefKind::Result(_))
    }

    fn name(&self, id: TypeId) -> String {
        let definition = &self.resolve.types[id];
        match &definition.name {
            Some(name) => name.clone(),
            None => format!("a {}", definition.kind.as_str()),
        }
    }

    /// The name of a type's function in `lift` and `lower`.
    fn function(&self, id: TypeId) -> Ident {
        let definition = &self.resolve.types[id];
        let interface = match definition.owner {
            TypeOwner::Interface(interface) => self.module(interface).to_string(),
            _ => String::new(),
        };
        let name = definition
            .name
            .as_deref()
            .unwrap_or_default()
            .to_snake_case();
        format_ident!("{interface}_{name}")
    }

    /// Whether `id` is a type `lift` and `lower` have a function for: it has a name of its own,
    /// and is neither another's alias nor a resource.
    fn is_defined(&self, id: TypeId) -> bool {
        !matches!(
            self.resolve.types[id].kind,
            TypeDefKind::Type(_) | TypeDefKind::Resource
        )
    }

    fn lifts(&self, id: TypeId) -> Generated<TokenStream> {
        if !self.is_defined(id) {
            return Ok(TokenStream::new());
        }
        let (function, ty) = (self.function(id), self.rust(&Type::Id(id))?);
        let value = self.lift_shape(id, From::Memory(0))?;
        Ok(quote! {
            #[allow(dead_code, unused_variables)]
            pub(super) fn #function<G: ::be_wasm_canonical::Guest>(
                guest: &mut G,
                bytes: &[u8],
            ) -> Result<#ty, String> {
                Ok(#value)
            }
        })
    }

    fn lowers(&self, id: TypeId) -> Generated<TokenStream> {
        if !self.is_defined(id) || self.holds_borrows(&Type::Id(id)) {
            return Ok(TokenStream::new());
        }
        let (function, ty) = (self.function(id), self.rust(&Type::Id(id))?);
        let store = self.lower_shape(id, 0)?;
        Ok(quote! {
            #[allow(dead_code, unused_variables)]
            pub(super) fn #function(
                handles: &mut ::be_wasm_canonical::Handles,
                lowering: &mut ::be_wasm_canonical::Lowering<'_>,
                part: usize,
                offset: usize,
                value: #ty,
            ) -> Result<(), String> {
                #store
                Ok(())
            }
        })
    }

    /// Lays `value`, a `ty`, out `at` bytes past `offset` of `part`.
    fn lower(&self, ty: &Type, at: usize) -> Generated<TokenStream> {
        let put = |bytes: TokenStream| quote! { lowering.put(part, offset + #at, #bytes); };
        Ok(match self.target(ty) {
            Type::Bool => put(quote! { [u8::from(value)] }),
            Type::Char => put(quote! { u32::from(value).to_le_bytes() }),
            Type::String => {
                quote! { lowering.bytes(part, offset + #at, value.into_bytes())?; }
            }
            Type::ErrorContext => return Err("an error context is not generated".to_owned()),
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Handle(Handle::Own(id)) => {
                    let (_, kind) = self.resource(*id)?;
                    put(quote! { handles.add(#kind, value.0)?.to_le_bytes() })
                }
                TypeDefKind::Handle(Handle::Borrow(_)) => return Err(LENT.to_owned()),
                _ if self.resolve.types[id].name.is_some() => {
                    let function = self.function(id);
                    quote! {
                        super::lower::#function(handles, lowering, part, offset + #at, value)?;
                    }
                }
                _ => self.lower_shape(id, at)?,
            },
            _ => put(quote! { value.to_le_bytes() }),
        })
    }

    fn lower_shape(&self, id: TypeId, at: usize) -> Generated<TokenStream> {
        Ok(match self.shape(id)? {
            Shape::Record(fields) => {
                let offsets = self.offsets(fields.iter().map(|(_, ty)| *ty));
                let mut stores = TokenStream::new();
                for ((name, ty), offset) in fields.iter().zip(offsets) {
                    let store = self.lower(ty, at + offset)?;
                    stores.extend(quote! {{ let value = value.#name; #store }});
                }
                stores
            }
            Shape::Tuple(types) => {
                let mut stores = TokenStream::new();
                for ((index, ty), offset) in types.iter().enumerate().zip(self.offsets(types)) {
                    let (index, store) = (
                        Literal::usize_unsuffixed(index),
                        self.lower(ty, at + offset)?,
                    );
                    stores.extend(quote! {{ let value = value.#index; #store }});
                }
                stores
            }
            Shape::Flags(_) => {
                quote! { lowering.put(part, offset + #at, value.bits().to_le_bytes()); }
            }
            Shape::Variant { cases, size } => {
                let payload = at + self.payload_offset(&cases, size);
                let ty = unsigned(size)?;
                let mut arms = TokenStream::new();
                for (index, (case, payload_type)) in cases.iter().enumerate() {
                    let index = Literal::usize_unsuffixed(index);
                    let put = quote! {
                        lowering.put(part, offset + #at, <#ty>::to_le_bytes(#index));
                    };
                    arms.extend(match (payload_type, self.unit(id)) {
                        (Some(ty), _) => {
                            let store = self.lower(ty, payload)?;
                            quote! { #case(value) => { #put #store } }
                        }
                        (None, true) => quote! { #case(()) => { #put } },
                        (None, false) => quote! { #case => { #put } },
                    });
                }
                quote! { match value { #arms } }
            }
            Shape::List(ty) => {
                if self.target(ty) == Type::U8 {
                    return Ok(quote! { lowering.bytes(part, offset + #at, value)?; });
                }
                let (size, align, store) = (self.size(ty), self.align(ty), self.lower(ty, 0)?);
                quote! {{
                    let part = lowering.list(part, offset + #at, value.len(), #size, #align)?;
                    for (index, value) in value.into_iter().enumerate() {
                        let offset = index * #size;
                        #store
                    }
                }}
            }
        })
    }

    /// `value`, a result that is one core value, as that value.
    fn lower_flat(&self, ty: &Type) -> Generated<TokenStream> {
        Ok(match self.target(ty) {
            Type::Bool => quote! { i32::from(value) },
            Type::Char => quote! { u32::from(value) as i32 },
            Type::F32 | Type::F64 => quote! { value },
            Type::U64 | Type::S64 => quote! { value as i64 },
            Type::Id(id) => match &self.resolve.types[id].kind {
                TypeDefKind::Handle(Handle::Own(id)) => {
                    let (_, kind) = self.resource(*id)?;
                    quote! { ::be_wasm_canonical::Guest::handles(guest).add(#kind, value.0)? as i32 }
                }
                TypeDefKind::Handle(Handle::Borrow(_)) => return Err(LENT.to_owned()),
                _ => match self.shape(id)? {
                    Shape::Flags(_) => quote! { value.bits() as i32 },
                    Shape::Variant { cases, .. } if cases.iter().all(|(_, ty)| ty.is_none()) => {
                        let arms = cases.iter().enumerate().map(|(index, (case, _))| {
                            let index = Literal::usize_unsuffixed(index);
                            let held = self.unit(id).then(|| quote! { (()) });
                            quote! { #case #held => #index }
                        });
                        quote! { match value { #(#arms),* } }
                    }
                    _ => {
                        return Err(format!(
                            "a {} that is one core value is not generated",
                            self.resolve.types[id].kind.as_str()
                        ));
                    }
                },
            },
            _ => quote! { value as i32 },
        })
    }

    fn import(&self, id: &str, module: &Ident, function: &Function) -> Generated<Import> {
        let signature = self
            .resolve
            .wasm_signature(self.world, AbiVariant::GuestImport, function);
        let name = method_name(self.resolve, function);
        let arguments: Vec<(Ident, TokenStream)> = signature
            .params
            .iter()
            .enumerate()
            .map(|(index, ty)| (format_ident!("a{index}"), core(ty)))
            .collect();
        let names: Vec<Ident> = function
            .params
            .iter()
            .map(|param| format_ident!("p_{}", param.name.to_snake_case()))
            .collect();
        let types: Vec<&Type> = function.params.iter().map(|param| &param.ty).collect();
        let (from, tuple) = match signature.indirect_params {
            true => {
                let tuple = self.sizes.params(types.iter().copied());
                let size = tuple.size.size_wasm32();
                let align = Literal::usize_unsuffixed(tuple.align.align_wasm32());
                let read = quote! {
                    let bytes = ::be_wasm_canonical::value::<#size>(guest, flat[0] as u32, #align)?;
                    let bytes = &bytes[..];
                };
                (From::Memory(0), read)
            }
            false => (From::Flat(0), TokenStream::new()),
        };
        let (mut lifted, mut parameters) = (tuple, Vec::new());
        for ((name, ty), from) in names.iter().zip(&types).zip(self.places(&types, from)?) {
            let value = self.lift(ty, from)?;
            lifted.extend(quote! { let #name = #value; });
            let ty = self.rust(ty)?;
            parameters.push(quote! { #name: #ty });
        }
        let result = function.result.as_ref();
        let returned = result.map(|ty| self.rust(ty)).transpose()?;
        let arrow = returned.as_ref().map(|ty| quote! { -> #ty });
        let (core, lowered) = match (result, signature.retptr) {
            (None, _) => (None, quote! { Ok(value) }),
            (Some(ty), false) => {
                let core = signature.results.first().map(core);
                let value = self.lower_flat(ty)?;
                (core, quote! { Ok(#value) })
            }
            (Some(ty), true) => {
                let (size, align) = (self.size(ty), self.align(ty));
                let store = self.lower(ty, 0)?;
                let last = signature.params.len() - 1;
                let lower = quote! {
                    let mut head = [0u8; #size];
                    let mut lowered = ::be_wasm_canonical::Lowering::new(&mut head, #align);
                    {
                        let handles = ::be_wasm_canonical::Guest::handles(guest);
                        let (lowering, part, offset) = (&mut lowered, 0usize, 0usize);
                        #store
                    }
                    lowered.give(guest, flat[#last] as u32)
                };
                (None, lower)
            }
        };
        let export = format!("{id}#{}", function.name);
        let owes = result.is_some_and(|ty| self.holds_lists(ty));
        let method = quote! {
            #[allow(clippy::too_many_arguments)]
            fn #name(&mut self, #(#parameters),*) #arrow;
        };
        let called = quote! { host.#name(#(#names),*) };
        Ok(self.assembled(Assembled {
            id,
            module,
            wit: &function.name,
            export,
            name,
            method,
            arguments,
            pointers: pointers(&signature.params),
            core,
            lifted,
            called,
            lowered,
            owes,
        }))
    }

    /// The core names of the functions the world's interfaces export, if any do.
    fn exports(&self) -> Generated<Option<TokenStream>> {
        let mut modules = Vec::new();
        for item in self.resolve.worlds[self.world].exports.values() {
            let WorldItem::Interface { id: interface, .. } = item else {
                return Err("the world exports a function of its own".to_owned());
            };
            let id = self
                .resolve
                .id_of(*interface)
                .ok_or("an interface has no name")?;
            let module = self.module(*interface);
            let functions = self.resolve.interfaces[*interface].functions.keys();
            let names = functions.map(|function| {
                let constant = format_ident!("{}", function.to_snake_case().to_uppercase());
                let name = format!("{id}#{function}");
                quote! { pub const #constant: &str = #name; }
            });
            modules.push(quote! { pub mod #module { #(#names)* } });
        }
        Ok((!modules.is_empty()).then(|| {
            quote! {
                /// What the guest exports each function of its own by.
                pub mod exports { #(#modules)* }
            }
        }))
    }

    /// A resource's `[resource-drop]` import.
    fn dropping(&self, id: &str, module: &Ident, resource: TypeId, kind: u32) -> Import {
        let resource = self.resolve.types[resource]
            .name
            .as_deref()
            .unwrap_or_default();
        let wit = format!("[resource-drop]{resource}");
        let name = format_ident!("{}_drop", resource.to_snake_case());
        let ty = format_ident!("{}", resource.to_upper_camel_case());
        self.assembled(Assembled {
            id,
            module,
            wit: &wit,
            export: format!("{id}#{wit}"),
            method: quote! { fn #name(&mut self, this: #ty); },
            name: name.clone(),
            arguments: vec![(format_ident!("a0"), quote! { i32 })],
            pointers: 0,
            core: None,
            lifted: quote! {
                let object = ::be_wasm_canonical::Guest::handles(guest).take(#kind, flat[0] as u32)?;
            },
            called: quote! { host.#name(super::#module::#ty(object)) },
            lowered: quote! { Ok(value) },
            owes: false,
        })
    }

    fn assembled(&self, import: Assembled<'_>) -> Import {
        let Assembled {
            id,
            module,
            wit,
            export,
            name,
            method,
            arguments,
            pointers,
            core,
            lifted,
            called,
            lowered,
            owes,
        } = import;
        let glue = format_ident!("{module}_{name}");
        let within = self.within;
        let (names, types): (Vec<_>, Vec<_>) = arguments.into_iter().unzip();
        let answered = core.clone().unwrap_or(quote! { () });
        let returned = core.map(|ty| quote! { -> #ty });
        let dollar = Punct::new('$', Spacing::Alone);
        let constant = format_ident!("{}", name.to_string().to_uppercase());
        Import {
            method,
            named: quote! { pub const #constant: &str = #wit; },
            glue: quote! {
                #[allow(clippy::too_many_arguments, clippy::unit_arg, unused_variables)]
                pub fn #glue<G>(guest: &mut G, #(#names: #types),*) -> Result<#answered, String>
                where
                    G: ::be_wasm_canonical::Guest,
                    G::Host: super::#module::Host,
                {
                    #[allow(unused_imports)]
                    use super::#module::Host as _;
                    let flat: &[u64] = &[#(::be_wasm_canonical::Core::bits(#names)),*];
                    #lifted
                    let value = ::be_wasm_canonical::Guest::host(guest, #wit, |host| #called)?;
                    #lowered
                }
            },
            listed: quote! {
                #dollar crate::#within::glue::#glue, #id, #wit, #export, #owes, #pointers,
                    (#(#names: #types),*) #returned;
            },
        }
    }

    /// A type as the host's own module has it: a resource, a type that holds one, or an alias.
    /// One that holds none is `shared` with the guest's.
    fn define(&self, id: TypeId, shared: &mut Vec<Ident>) -> Generated<TokenStream> {
        let definition = &self.resolve.types[id];
        let name = format_ident!(
            "{}",
            definition
                .name
                .as_deref()
                .unwrap_or_default()
                .to_upper_camel_case()
        );
        if let TypeDefKind::Resource = definition.kind {
            let wit = definition.name.as_deref();
            return Ok(quote! {
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct #name(pub u32);

                impl #name {
                    /// Its name in the WIT.
                    #[allow(dead_code)]
                    pub const NAME: &str = #wit;
                }
            });
        }
        if let TypeDefKind::Type(ty) = &definition.kind {
            // Another interface's type under its own name is taken from there.
            if let Type::Id(target) = self.target(ty)
                && self.resolve.types[target].owner != definition.owner
            {
                let path = self.path(target)?;
                return Ok(quote! { pub use #path as #name; });
            }
            let ty = self.rust(ty)?;
            return Ok(quote! { pub type #name = #ty; });
        }
        if !self.holds_handles(&Type::Id(id)) {
            shared.push(name);
            return Ok(TokenStream::new());
        }
        Ok(match self.shape(id)? {
            Shape::Record(fields) => {
                let mut defined = Vec::new();
                for (field, ty) in fields {
                    let ty = self.rust(ty)?;
                    defined.push(quote! { pub #field: #ty });
                }
                quote! {
                    #[derive(Clone, Debug)]
                    pub struct #name { #(#defined),* }
                }
            }
            Shape::Variant { .. } => {
                let TypeDefKind::Variant(variant) = &definition.kind else {
                    return Err(format!("{name} is named and is no variant"));
                };
                let mut defined = Vec::new();
                for case in &variant.cases {
                    let name = format_ident!("{}", case.name.to_upper_camel_case());
                    let payload = case.ty.as_ref().map(|ty| self.rust(ty)).transpose()?;
                    let payload = payload.map(|ty| quote! { (#ty) });
                    defined.push(quote! { #name #payload });
                }
                quote! {
                    #[derive(Clone, Debug)]
                    pub enum #name { #(#defined),* }
                }
            }
            _ => {
                let kind = &definition.kind;
                return Err(format!(
                    "a named {} of handles is not generated",
                    kind.as_str()
                ));
            }
        })
    }
}

struct Assembled<'a> {
    id: &'a str,
    module: &'a Ident,
    wit: &'a str,
    export: String,
    name: Ident,
    method: TokenStream,
    arguments: Vec<(Ident, TokenStream)>,
    /// Which of them are or may be pointers, a bit each from the lowest.
    pointers: u32,
    core: Option<TokenStream>,
    lifted: TokenStream,
    called: TokenStream,
    lowered: TokenStream,
    owes: bool,
}

const LENT: &str = "a host lends a guest no handle, so a result cannot hold a borrow";

fn discriminant(cases: usize) -> usize {
    match cases {
        0..=0x100 => 1,
        0x101..=0x1_0000 => 2,
        _ => 4,
    }
}

fn pointers(parameters: &[WasmType]) -> u32 {
    let pointer = |ty: &WasmType| matches!(ty, WasmType::Pointer | WasmType::PointerOrI64);
    (0..)
        .zip(parameters)
        .filter(|(_, ty)| pointer(ty))
        .fold(0, |pointers, (index, _)| pointers | 1 << index)
}

fn core(ty: &WasmType) -> TokenStream {
    match ty {
        WasmType::I32 | WasmType::Pointer | WasmType::Length => quote! { i32 },
        WasmType::I64 | WasmType::PointerOrI64 => quote! { i64 },
        WasmType::F32 => quote! { f32 },
        WasmType::F64 => quote! { f64 },
    }
}

/// A function's name in its `Host`.
fn method_name(resolve: &Resolve, function: &Function) -> Ident {
    let own = function.item_name().to_snake_case();
    match function.kind.resource() {
        Some(resource) => {
            let resource = resolve.types[resource].name.as_deref().unwrap_or_default();
            let own = match function.kind {
                FunctionKind::Constructor(_) => "new",
                _ => own.as_str(),
            };
            format_ident!("{}_{own}", resource.to_snake_case())
        }
        None => field(&own),
    }
}
