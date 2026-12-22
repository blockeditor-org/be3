//! `#[interface]`: a protocol defined in Rust (projects/be3/plans/unified_serialization.md, Design), taking
//! over from be-wasm-ops-bindgen for our own protocols.
//!
//! On a module, it reads the module's traits as the interface's functions: a plain trait's
//! functions are the interface's, and a `#[resource]` trait is a resource, its
//! `#[constructor] fn new(..)` making one and its `&self` methods its methods. A function
//! `async fn f(..) -> T` is a call answered with `T` (nothing for none); `fn f(..) -> Stream<T>`
//! streams `T`s. A parameter marked `#[secret]` has the arguments it travels in zeroed once
//! decoded, and on every way its host refuses the call or drops it unserved; its type zeroes
//! itself when dropped (it implements `be_wasm_ops::ZeroesOnDrop`, as be-wasm-password's
//! `Password` does, and the compiler refuses any other), so a secret decoded before a later
//! argument failed to decode is zeroed as it drops. The frame the arguments arrived in is the
//! transport's, which this does not zero, nor does the side that sends a secret zero what it
//! encoded. Every other item of the module stays as it is, the types the functions take and
//! give among them, which are `be_wasm_schema::Schema` types.
//!
//! It adds to the module what be-wasm-ops-bindgen generates for an import, in its shapes:
//! `guest`, a wasm guest's calls (`guest::f(..) -> Pending<T>`, and a struct per resource);
//! `embed`, what its host takes them as (`embed::Call`, with `accept`, `accepts`, `refuse` and
//! `op`, and a handle per resource); `METHODS`, each method's id, name and the kind of op it
//! starts (`be_wasm_ops::Method`); and `__args`, each method's id and its arguments as a
//! `Schema` struct.
//!
//! A method marked `#[standing]` starts ops that never hold up settle
//! (`be_wasm_ops::OpKind::Standing`): a watch answering once something changes, a socket's next
//! message. Every other method's are awaited, but for a resource's constructor, whose op is open
//! for as long as the resource lives, and a `*Watch` resource's `next`, which are standing by
//! what they are. An op's `Start` frame carries its kind, which a host relaying frames reads
//! (`be_wasm_ops::open`). Arguments and answers travel in
//! be-wasm-schema's format (`be_wasm_ops::wire::Schema`).
//!
//! `#[interface(package = "...", export)]` marks one a guest exports, as a world exports it:
//! in place of `guest` and `embed::Call` it adds `exports` (the `Guest` trait the guest
//! implements, a `Guest{Resource}` trait per resource, and `dispatch`, which serves a call the
//! host started) and `embed`, the host's calls into the guest (a function per call answering a
//! `be_wasm_ops::Ticket`, and a handle per resource). An exported stream is refused.
//!
//! `#[interface(package = "...", network)]` marks one a client calls over a socket
//! (`be_wasm_ops::net`) rather than a guest its host: in place of `guest` it adds `client`, whose
//! calls take the connection's `Caller` first and may be made and awaited on any thread. Its
//! server takes them as a host does, with `embed`. A resource is refused.
//!
//! Each method's id is its interface's above sixteen bits of the method's own (be-wasm-schema-lock's
//! `interface_ids`). The interface's comes from the repository's `projects/be3/interfaces.lock`, which
//! numbers every interface of every crate by `package/interface`, so interfaces of any crates
//! served on one channel never share an id; the method's from its crate's `schema.lock`,
//! whose entry for the interface gives each method an id as a struct's gives a field. Each
//! method's arguments' struct has its own entry too, so an argument list grows as a record
//! does. ./scripts/verify writes both (be-tool-fix-rust-source's schema_locks.rs) as the macro
//! numbers them.
//!
//! The ids are stable as the lockfiles keep them: a method keeps its id however the trait is
//! reordered, a removed one's id is retired and never given again, and so is a removed
//! interface's. Renaming a method or an interface is removing it and adding another, unless the
//! lockfile's entry is renamed with it. An interface `projects/be3/interfaces.lock` does not number yet
//! (built before ./scripts/verify updated it) has a provisional id from its name's hash, at
//! `be_wasm_schema_lock::PROVISIONAL` or above, which no numbered interface has; the update
//! replaces it.
//!
//! It refuses clearly what it cannot carry: type parameters and where clauses, a function with
//! a body, a reference or `impl Trait` argument, a parameter named as the generated code names
//! its own (`connection`, `reply`, `resource`, `stream`, `this`, or anything starting with
//! `__`), an interface named `interfaces`, and two methods, or a method and an item of the
//! module, whose generated names would be one.

use be_wasm_schema_lock::{Lock, args_name, interface_ids, interface_of, snake};
use heck::{ToShoutySnakeCase, ToUpperCamelCase};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{
    FnArg, GenericArgument, Ident, Item, ItemMod, ItemTrait, Pat, PathArguments, ReturnType, Token,
    TraitItem, Type, parse_macro_input, punctuated::Punctuated,
};

#[proc_macro_attribute]
pub fn interface(
    attribute: proc_macro::TokenStream,
    item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    let options = parse_macro_input!(attribute as Options);
    let module = parse_macro_input!(item as ItemMod);
    match expand(&options, module) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// `package = "..."`, and `export` for an interface a guest exports or `network` for one a client
/// calls over a socket.
struct Options {
    package: String,
    role: Role,
}

/// Who calls an interface, and whom.
#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// A guest, its host.
    Import,
    /// A host, its guest.
    Export,
    /// A client, its server.
    Network,
}

impl syn::parse::Parse for Options {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let mut package = None;
        let mut role = Role::Import;
        let metas = Punctuated::<syn::Meta, Token![,]>::parse_terminated(input)?;
        for meta in metas {
            match &meta {
                syn::Meta::Path(path) if role == Role::Import && path.is_ident("export") => {
                    role = Role::Export;
                }
                syn::Meta::Path(path) if role == Role::Import && path.is_ident("network") => {
                    role = Role::Network;
                }
                syn::Meta::NameValue(syn::MetaNameValue {
                    path,
                    value:
                        syn::Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Str(value),
                            ..
                        }),
                    ..
                }) if path.is_ident("package") => package = Some(value.value()),
                _ => {
                    return Err(syn::Error::new_spanned(
                        meta,
                        "#[interface] takes package = \"...\", and export for one a guest exports or network for one a client calls over a socket",
                    ));
                }
            }
        }
        Ok(Options {
            role,
            package: package.ok_or_else(|| {
                syn::Error::new(Span::call_site(), "#[interface] takes package = \"...\"")
            })?,
        })
    }
}

/// What a method answers.
enum Answer {
    /// A resource made.
    Made,
    /// A call answered with this.
    Call(Type),
    /// A stream of these.
    Stream(Type),
}

struct Param {
    name: Ident,
    /// What the generated code binds it as, a name no code of its own uses.
    bound: Ident,
    ty: Type,
    secret: bool,
}

/// The names a parameter may not take: those of the fields `embed::Call`'s cases and the
/// generated functions add beside the parameters.
const RESERVED: &[&str] = &["connection", "reply", "resource", "stream", "this"];

struct Method {
    /// Its name in Rust, `fetch` or a resource's `send`.
    ident: Ident,
    /// The resource it is of, if any.
    resource: Option<Ident>,
    answer: Answer,
    params: Vec<Param>,
    /// Its name on the wire: `package/interface#method`, or `#resource.method`.
    full: String,
    /// Its lockfile name: `method`, or `resource.method`.
    local: String,
    /// `__args`' constant of its id, and its arguments' struct.
    constant: Ident,
    args: Ident,
    /// `embed::Call`'s case for it.
    case: Ident,
    /// Its id (`interface_ids`).
    id: std::cell::Cell<u32>,
    /// Marked `#[standing]`.
    standing: bool,
}

fn has_attribute(attributes: &[syn::Attribute], name: &str) -> bool {
    attributes
        .iter()
        .any(|attribute| attribute.path().is_ident(name))
}

/// `Stream<T>`'s `T`, if `ty` is one.
fn stream_of(ty: &Type) -> Option<Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let last = path.path.segments.last()?;
    if last.ident != "Stream" {
        return None;
    }
    let PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };
    match arguments.args.first()? {
        GenericArgument::Type(item) => Some(item.clone()),
        _ => None,
    }
}

fn methods_of(
    options: &Options,
    interface: &Ident,
    item: &ItemTrait,
    resource: Option<&Ident>,
) -> syn::Result<Vec<Method>> {
    if !item.generics.params.is_empty() || item.generics.where_clause.is_some() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "an interface's traits take no type parameters or where clauses",
        ));
    }
    let mut methods = Vec::new();
    for member in &item.items {
        let TraitItem::Fn(function) = member else {
            return Err(syn::Error::new_spanned(
                member,
                "an interface's traits hold only its functions",
            ));
        };
        let signature = &function.sig;
        if !signature.generics.params.is_empty() || signature.generics.where_clause.is_some() {
            return Err(syn::Error::new_spanned(
                &signature.generics,
                "an interface's functions take no type parameters or where clauses: each argument's type is a Schema type",
            ));
        }
        if let Some(body) = &function.default {
            return Err(syn::Error::new_spanned(
                body,
                "an interface's functions have no body: the guest or host implements them",
            ));
        }
        let constructor = has_attribute(&function.attrs, "constructor");
        let standing = has_attribute(&function.attrs, "standing");
        if standing && constructor {
            return Err(syn::Error::new_spanned(
                signature,
                "a constructor's op is standing already: it is open for as long as the resource lives",
            ));
        }
        let mut params = Vec::new();
        let mut takes_self = false;
        for input in &signature.inputs {
            match input {
                FnArg::Receiver(receiver) => {
                    if receiver.reference.is_none() || receiver.mutability.is_some() {
                        return Err(syn::Error::new_spanned(
                            receiver,
                            "a resource's method takes &self",
                        ));
                    }
                    takes_self = true;
                }
                FnArg::Typed(typed) => {
                    let Pat::Ident(name) = &*typed.pat else {
                        return Err(syn::Error::new_spanned(
                            &typed.pat,
                            "an interface's parameters are named",
                        ));
                    };
                    let text = name.ident.unraw().to_string();
                    if text.starts_with("__") || RESERVED.contains(&text.as_str()) {
                        return Err(syn::Error::new_spanned(
                            &name.ident,
                            format!(
                                "a parameter is not named `{text}`: the generated code names its own that way (any name starting with `__`, and {})",
                                RESERVED.join(", ")
                            ),
                        ));
                    }
                    if matches!(&*typed.ty, Type::Reference(_) | Type::ImplTrait(_)) {
                        return Err(syn::Error::new_spanned(
                            &typed.ty,
                            "an interface's arguments are owned Schema types, not references or impl Trait",
                        ));
                    }
                    let secret = has_attribute(&typed.attrs, "secret");
                    params.push(Param {
                        name: name.ident.clone(),
                        bound: format_ident!("__arg_{}", text),
                        ty: (*typed.ty).clone(),
                        secret,
                    });
                }
            }
        }
        let answer = match (
            &signature.output,
            constructor,
            signature.asyncness.is_some(),
        ) {
            (ReturnType::Default, true, false) => Answer::Made,
            (_, true, _) => {
                return Err(syn::Error::new_spanned(
                    signature,
                    "a constructor is `#[constructor] fn new(..)`, neither async nor answering",
                ));
            }
            (ReturnType::Default, false, true) => Answer::Call(syn::parse_quote!(())),
            (ReturnType::Type(_, ty), false, true) => Answer::Call((**ty).clone()),
            (ReturnType::Type(_, ty), false, false) => match stream_of(ty) {
                Some(item) => Answer::Stream(item),
                None => {
                    return Err(syn::Error::new_spanned(
                        signature,
                        "a function is `async fn` answering once, or `fn` answering Stream<T>",
                    ));
                }
            },
            (ReturnType::Default, false, false) => {
                return Err(syn::Error::new_spanned(
                    signature,
                    "a function is `async fn` answering once, or `fn` answering Stream<T>",
                ));
            }
        };
        match (resource, takes_self, constructor) {
            (Some(_), false, false) | (None, true, _) | (Some(_), true, true) => {
                return Err(syn::Error::new_spanned(
                    signature,
                    "a resource's methods take &self, its constructor does not, and an interface's functions do not",
                ));
            }
            (None, false, true) => {
                return Err(syn::Error::new_spanned(
                    signature,
                    "only a #[resource] trait has a constructor",
                ));
            }
            _ => {}
        }
        let ident = signature.ident.clone();
        let local = match resource {
            Some(resource) => format!("{}.{ident}", snake(&resource.to_string())),
            None => ident.to_string(),
        };
        let qualified = format!("{interface}_{}", local.replace('.', "_"));
        methods.push(Method {
            full: format!("{}/{interface}#{local}", options.package),
            constant: format_ident!("{}", qualified.to_shouty_snake_case()),
            args: format_ident!("{}", args_name(&interface.to_string(), &local)),
            local,
            case: match resource {
                Some(resource) => {
                    format_ident!("{resource}{}", ident.to_string().to_upper_camel_case())
                }
                None => format_ident!("{}", ident.to_string().to_upper_camel_case()),
            },
            id: std::cell::Cell::new(0),
            standing,
            ident,
            resource: resource.cloned(),
            answer,
            params,
        });
    }
    Ok(methods)
}

/// The repository's `projects/be3/interfaces.lock`, in the nearest directory above the crate that holds
/// one (its root), or none.
fn read_interfaces() -> syn::Result<Lock> {
    let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") else {
        return Ok(Lock::default());
    };
    for directory in std::path::Path::new(&root).ancestors() {
        let path = directory.join(be_wasm_schema_lock::INTERFACES_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                return Lock::parse(&text)
                    .map_err(|error| syn::Error::new(Span::call_site(), error));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(syn::Error::new(
                    Span::call_site(),
                    format!("{}: {error}", path.display()),
                ));
            }
        }
    }
    Ok(Lock::default())
}

/// The crate's `schema.lock`, beside its `Cargo.toml`, or none.
fn read_lock() -> syn::Result<Lock> {
    let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") else {
        return Ok(Lock::default());
    };
    let path = std::path::Path::new(&root).join(be_wasm_schema_lock::FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => Lock::parse(&text).map_err(|error| syn::Error::new(Span::call_site(), error)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Lock::default()),
        Err(error) => Err(syn::Error::new(
            Span::call_site(),
            format!("{}: {error}", path.display()),
        )),
    }
}

fn expand(options: &Options, mut module: ItemMod) -> syn::Result<TokenStream> {
    let interface = module.ident.clone();
    // The ids, from the module as the lockfile's update reads it, so both name the same methods.
    let mut as_written = module.clone();
    as_written.attrs.push(syn::parse_quote!(#[interface]));
    // The attribute being expanded is no longer among the module's, so its package is taken
    // from what it was given.
    let mut described = interface_of(&as_written).expect("marked an interface");
    described.package = options.package.clone();
    let Some((_, items)) = module.content.take() else {
        return Err(syn::Error::new_spanned(
            &module,
            "#[interface] goes on a module with its items inside",
        ));
    };
    let mut kept = Vec::new();
    let mut methods = Vec::new();
    let mut resources = Vec::new();
    for item in items {
        match item {
            Item::Trait(item) => {
                let resource = has_attribute(&item.attrs, "resource").then(|| item.ident.clone());
                methods.extend(methods_of(options, &interface, &item, resource.as_ref())?);
                resources.extend(resource);
            }
            item => kept.push(item),
        }
    }
    // Refused before the lockfile is read, which names only what compiles.
    let watched = watched(&methods, &resources)?;
    let ids = interface_ids(&read_interfaces()?, &read_lock()?, &described)
        .map_err(|error| syn::Error::new(Span::call_site(), error))?;
    // What the macro names for two methods would be one item: refused by name. (Its names live
    // in `__args` and `embed::Call`, which the module's own items never meet.)
    let mut taken: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for method in &methods {
        let names = [
            method.args.to_string(),
            method.constant.to_string(),
            format!("Call::{}", method.case),
        ];
        for name in names {
            if let Some(other) = taken.insert(name.clone(), format!("`{}`", method.local)) {
                return Err(syn::Error::new(
                    method.ident.span(),
                    format!(
                        "`{}` and {other} would both be named `{name}` in what #[interface] generates: rename one",
                        method.local
                    ),
                ));
            }
        }
    }
    for method in &methods {
        let at = described
            .methods
            .iter()
            .position(|(local, _)| *local == method.local)
            .expect("the lockfile reads the methods the macro does");
        method.id.set(ids[at]);
    }
    let args = arguments(&methods);
    let interface_name = format!("{}/{interface}", options.package);
    let watches = watched.iter().map(|(_, open, next, _)| {
        let (open, next) = (&open.constant, &next.constant);
        quote! {
            ::be_wasm_ops::Watching {
                interface: #interface_name,
                open: __args::#open,
                next: __args::#next,
            }
        }
    });
    let sides = match options.role {
        Role::Network => {
            let client = client(&methods)?;
            let embed = embed(&methods, &resources);
            quote! {
                /// A client's calls over a socket (`be_wasm_ops::net`).
                pub mod client {
                    #[allow(unused_imports)]
                    use super::*;
                    #client
                }

                /// What a server takes the calls as.
                pub mod embed {
                    #[allow(unused_imports)]
                    use super::*;
                    #embed
                }
            }
        }
        Role::Import => {
            let mut guest = guest(&methods, &resources);
            for (resource, open, next, value) in &watched {
                let (open, next) = (&open.constant, &next.constant);
                guest.extend(quote! {
                    impl ::be_wasm_ops::Watched for #resource {
                        type Value = #value;

                        const INTERFACE: &'static str = #interface_name;
                        const OPEN: ::be_wasm_ops::MethodId = __args::#open;
                        const NEXT: ::be_wasm_ops::MethodId = __args::#next;

                        fn open() -> Self {
                            Self::new()
                        }

                        fn next(&self) -> ::be_wasm_ops::guest::Pending<#value, ::be_wasm_ops::wire::Schema> {
                            #resource::next(self)
                        }
                    }
                });
            }
            let embed = embed(&methods, &resources);
            quote! {
                /// A wasm guest's calls (`be_wasm_ops::guest`).
                pub mod guest {
                    #[allow(unused_imports)]
                    use super::*;
                    #guest
                }

                /// What a host takes the calls as.
                pub mod embed {
                    #[allow(unused_imports)]
                    use super::*;
                    #embed
                }
            }
        }
        Role::Export => {
            let exports = exports(&methods, &resources)?;
            let embed = embed_export(&methods, &resources);
            quote! {
                /// What a wasm guest that exports the interface implements, and its dispatch.
                pub mod exports {
                    #[allow(unused_imports)]
                    use super::*;
                    #exports
                }

                /// A host's calls into the guest.
                pub mod embed {
                    #[allow(unused_imports)]
                    use super::*;
                    #embed
                }
            }
        }
    };
    let named = methods.iter().map(as_method);
    let (attributes, visibility) = (&module.attrs, &module.vis);
    Ok(quote! {
        #(#attributes)*
        #visibility mod #interface {
            #(#kept)*

            #[doc(hidden)]
            pub mod __args {
                #[allow(unused_imports)]
                use super::*;
                #args
            }

            #sides

            /// The latest-value watches among its resources: each `*Watch` made with no
            /// arguments whose one method, `next`, answers its value once it changed.
            pub const WATCHES: &[::be_wasm_ops::Watching] = &[#(#watches),*];

            /// Each method's id, name and the kind of op it starts.
            pub const METHODS: &[::be_wasm_ops::Method] = &[#(#named),*];

            /// The method of this interface `method` is the id of: its name and the kind of op
            /// it starts, which a call of it starts with.
            pub fn method(method: ::be_wasm_ops::MethodId) -> ::core::option::Option<::be_wasm_ops::Method> {
                METHODS.iter().find(|named| named.id == method).copied()
            }
        }
    })
}

/// The resources that are latest-value watches (`be_wasm_ops::Watched`): named `*Watch`, with a
/// constructor taking nothing and one method, `async fn next(&self) -> T`; each with its
/// constructor, its `next` and `T`. Every `*Watch` is a watch, whose `next` is standing: one that
/// is not shaped as one (a constructor, and a `next` taking nothing and answering once) is
/// refused rather than counted as something else.
fn watched<'a>(
    methods: &'a [Method],
    resources: &'a [Ident],
) -> syn::Result<Vec<(&'a Ident, &'a Method, &'a Method, &'a Type)>> {
    let mut watched = Vec::new();
    for resource in resources {
        if !resource.to_string().ends_with("Watch") {
            continue;
        }
        let of: Vec<&Method> = methods
            .iter()
            .filter(|method| method.resource.as_ref() == Some(resource))
            .collect();
        let open = of
            .iter()
            .find(|method| matches!(method.answer, Answer::Made));
        let next = of.iter().find(|method| {
            method.ident == "next"
                && method.params.is_empty()
                && matches!(method.answer, Answer::Call(_))
        });
        let (Some(open), Some(next), 2) = (open, next, of.len()) else {
            return Err(syn::Error::new(
                resource.span(),
                format!(
                    "`{resource}` is named as a watch, which has a constructor and one method, \
                     `async fn next(&self) -> T`, answering once what it watches changed: give it \
                     that shape, or a name not ending in `Watch`"
                ),
            ));
        };
        if let (true, Answer::Call(value)) = (open.params.is_empty(), &next.answer) {
            watched.push((resource, *open, *next, value));
        }
    }
    Ok(watched)
}

/// `method` as `be_wasm_ops::Method`: its id, name and the kind of op it starts, which a call of
/// it starts with (`Connection::start`) and its `Start` frame carries.
fn as_method(method: &Method) -> TokenStream {
    let (constant, full) = (&method.constant, &method.full);
    // A `*Watch` resource's `next` answers once what it watches changes, whatever its
    // constructor takes.
    let watch_next = method.ident == "next"
        && method
            .resource
            .as_ref()
            .is_some_and(|resource| resource.to_string().ends_with("Watch"));
    let standing = method.standing || matches!(method.answer, Answer::Made) || watch_next;
    let op = match standing {
        true => quote!(Standing),
        false => quote!(Awaited),
    };
    quote! {
        ::be_wasm_ops::Method {
            id: __args::#constant,
            name: #full,
            op: ::be_wasm_ops::OpKind::#op,
        }
    }
}

fn arguments(methods: &[Method]) -> TokenStream {
    let each = methods.iter().map(|method| {
        let (constant, args) = (&method.constant, &method.args);
        let fields = method
            .params
            .iter()
            .map(|Param { name, ty, .. }| quote!(pub #name: #ty,));
        let id = method.id.get();
        quote! {
            pub const #constant: ::be_wasm_ops::MethodId = #id;

            #[derive(::be_wasm_schema::Schema)]
            #[schema(unfrozen)]
            pub struct #args { #(#fields)* }
        }
    });
    quote!(#(#each)*)
}

/// `__args`' struct of `method`'s arguments, from bindings of its parameters' names.
fn construct(method: &Method) -> TokenStream {
    let args = &method.args;
    let names = method.params.iter().map(|param| &param.name);
    quote! {
        ::be_wasm_ops::wire::Encoded::<::be_wasm_ops::wire::Schema, _>::new(
            &__args::#args { #(#names),* }
        )
    }
}

fn guest(methods: &[Method], resources: &[Ident]) -> TokenStream {
    let schema = quote!(::be_wasm_ops::wire::Schema);
    let mut free = Vec::new();
    let mut of_resource: Vec<(Ident, Vec<TokenStream>)> = resources
        .iter()
        .map(|resource| (resource.clone(), Vec::new()))
        .collect();
    for method in methods {
        let ident = &method.ident;
        let params = method
            .params
            .iter()
            .map(|Param { name, ty, .. }| quote!(#name: #ty));
        let args = construct(method);
        let described = as_method(method);
        let (answer, call) = match &method.answer {
            Answer::Made => (
                quote!(Self),
                quote!(Self(::be_wasm_ops::guest::open(#described, &#args))),
            ),
            Answer::Call(ty) => (
                quote!(::be_wasm_ops::guest::Pending<#ty, #schema>),
                quote!(::be_wasm_ops::guest::call(#described, &#args)),
            ),
            Answer::Stream(ty) => (
                quote!(::be_wasm_ops::guest::Stream<#ty, #schema>),
                quote!(::be_wasm_ops::guest::stream(#described, &#args)),
            ),
        };
        match &method.resource {
            None => free.push(quote! {
                pub fn #ident(#(#params),*) -> #answer {
                    #call
                }
            }),
            Some(resource) => {
                let item = match method.answer {
                    Answer::Made => quote! {
                        pub fn #ident(#(#params),*) -> #answer {
                            #call
                        }
                    },
                    _ => quote! {
                        pub fn #ident(&self, #(#params),*) -> #answer {
                            ::be_wasm_ops::guest::with_parent(self.0.op(), || #call)
                        }
                    },
                };
                if let Some((_, items)) = of_resource.iter_mut().find(|(name, _)| name == resource)
                {
                    items.push(item);
                }
            }
        }
    }
    let structs = of_resource.into_iter().map(|(resource, items)| {
        quote! {
            pub struct #resource(::be_wasm_ops::guest::Resource);

            impl #resource {
                #(#items)*

                pub fn op(&self) -> ::be_wasm_ops::OpId {
                    self.0.op()
                }

                pub fn ended(&self) -> bool {
                    self.0.ended()
                }
            }
        }
    });
    quote! {
        #(#free)*
        #(#structs)*
    }
}

/// A network interface's client side: a function per call, taking the connection it goes over.
fn client(methods: &[Method]) -> syn::Result<TokenStream> {
    let schema = quote!(::be_wasm_ops::wire::Schema);
    let calls = methods
        .iter()
        .map(|method| {
            if method.resource.is_some() {
                return Err(syn::Error::new(
                    method.ident.span(),
                    format!("{}: a network interface has no resources", method.full),
                ));
            }
            let (answer, start) = match &method.answer {
                Answer::Call(ty) => (
                    quote!(::be_wasm_ops::net::Pending<#ty, #schema>),
                    quote!(::be_wasm_ops::net::call),
                ),
                Answer::Stream(ty) => (
                    quote!(::be_wasm_ops::net::Stream<#ty, #schema>),
                    quote!(::be_wasm_ops::net::stream),
                ),
                Answer::Made => unreachable!("only a resource has a constructor"),
            };
            let ident = &method.ident;
            let params = method
                .params
                .iter()
                .map(|Param { name, ty, .. }| quote!(#name: #ty));
            let args = construct(method);
            let described = as_method(method);
            Ok(quote! {
                pub fn #ident(
                    connection: &(impl ::be_wasm_ops::net::Caller + ::core::clone::Clone),
                    #(#params),*
                ) -> #answer {
                    #start(
                        ::be_wasm_ops::net::share(connection),
                        ::core::option::Option::None,
                        #described,
                        &#args,
                    )
                }
            })
        })
        .collect::<syn::Result<Vec<_>>>()?;
    Ok(quote!(#(#calls)*))
}

fn embed(methods: &[Method], resources: &[Ident]) -> TokenStream {
    let schema = quote!(::be_wasm_ops::wire::Schema);
    let mut cases = Vec::new();
    let mut arms = Vec::new();
    let mut refusals = Vec::new();
    let mut ops = Vec::new();
    let mut accepted = Vec::new();
    let mut debugs = Vec::new();
    for method in methods {
        let (case, constant, args) = (&method.case, &method.constant, &method.args);
        let names: Vec<&Ident> = method.params.iter().map(|param| &param.name).collect();
        let bound: Vec<&Ident> = method.params.iter().map(|param| &param.bound).collect();
        let fields = method
            .params
            .iter()
            .map(|Param { name, ty, .. }| quote!(#name: #ty));
        let this = (method.resource.is_some() && !matches!(method.answer, Answer::Made))
            .then(|| {
                method
                    .resource
                    .as_ref()
                    .map(|resource| (quote!(this: #resource), quote!(this: #resource(__parent))))
            })
            .flatten();
        let (this_field, this_value) = match this {
            Some((field, value)) => (Some(field), Some(value)),
            None => (None, None),
        };
        let (answer_field, answer_value, op_of, refused_op) =
            match (&method.answer, &method.resource) {
                (Answer::Made, Some(resource)) => (
                    quote!(resource: #resource),
                    quote!(resource: #resource(op)),
                    quote!(Call::#case { resource, .. } => resource.op()),
                    quote!(Call::#case { resource, .. } => resource.op()),
                ),
                (Answer::Call(ty), _) => (
                    quote!(reply: ::be_wasm_ops::Reply<#ty, #schema>),
                    quote!(reply: ::be_wasm_ops::Reply::new(connection, op)),
                    quote!(Call::#case { reply, .. } => reply.op()),
                    quote!(Call::#case { reply, .. } => reply.into_op()),
                ),
                (Answer::Stream(ty), _) => (
                    quote!(stream: ::be_wasm_ops::Producer<#ty, #schema>),
                    quote!(stream: ::be_wasm_ops::Producer::new(op)),
                    quote!(Call::#case { stream, .. } => stream.op()),
                    quote!(Call::#case { stream, .. } => stream.op()),
                ),
                (Answer::Made, None) => unreachable!("only a resource has a constructor"),
            };
        let needs_parent = this_value.is_some();
        let this_field = this_field.into_iter();
        let this_value = this_value.into_iter();
        cases.push(quote! { #case { #(#this_field,)* #answer_field, #(#fields,)* } });
        ops.push(op_of);
        refusals.push(refused_op);
        accepted.push(quote!(__args::#constant));
        let secret = method.params.iter().any(|param| param.secret);
        let scrub = secret.then(|| quote!(started.scrub_args();));
        // A secret's type zeroes itself when dropped, which the compiler checks.
        let zeroes = method
            .params
            .iter()
            .filter(|param| param.secret)
            .map(|param| {
                let ty = &param.ty;
                quote_spanned! {ty.span()=>
                    const _: () = {
                        fn must<T: ::be_wasm_ops::ZeroesOnDrop>() {}
                        let _ = must::<#ty>;
                    };
                }
            });
        // A resource's method started with no resource is no call of it.
        let parent = needs_parent.then(|| {
            quote! {
                let ::core::option::Option::Some(__parent) = started.parent else {
                    started.scrub_args();
                    connection.complete(
                        op,
                        ::be_wasm_ops::Outcome::Err(::be_wasm_ops::OpError::Unsupported),
                    );
                    return ::core::option::Option::None;
                };
            }
        });
        arms.push(quote! {
            __args::#constant => {
                #(#zeroes)*
                #parent
                let decoded = ::be_wasm_ops::decode::<
                    ::be_wasm_ops::wire::Decoded<#schema, __args::#args>,
                >(started.args())
                .map(|decoded| decoded.0);
                #scrub
                match decoded {
                    ::core::option::Option::Some(__args::#args { #(#names: #bound),* }) => {
                        Call::#case { #(#this_value,)* #answer_value, #(#names: #bound,)* }
                    }
                    ::core::option::Option::None => {
                        started.scrub_args();
                        connection.complete(
                            op,
                            ::be_wasm_ops::Outcome::Err(::be_wasm_ops::OpError::Unsupported),
                        );
                        return ::core::option::Option::None;
                    }
                }
            }
        });
        // Its Debug leaves out what a secret argument holds.
        let shown = method.params.iter().map(|param| {
            let (name, bound) = (&param.name, &param.bound);
            let text = name.to_string();
            match param.secret {
                true => quote!(.field(#text, &"..")),
                false => quote!(.field(#text, #bound)),
            }
        });
        let names_in_debug: Vec<&Ident> = method.params.iter().map(|param| &param.name).collect();
        let bound_in_debug: Vec<&Ident> = method.params.iter().map(|param| &param.bound).collect();
        let case_text = case.to_string();
        debugs.push(quote! {
            Call::#case { #(#names_in_debug: #bound_in_debug,)* .. } => {
                let _ = (#(&#bound_in_debug,)*);
                formatter
                    .debug_struct(#case_text)
                    .field("op", &self.op())
                    #(#shown)*
                    .finish_non_exhaustive()
            }
        });
    }
    let handles = resources.iter().map(|resource| {
        quote! {
            #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
            pub struct #resource(pub ::be_wasm_ops::OpId);

            impl #resource {
                pub fn op(self) -> ::be_wasm_ops::OpId {
                    self.0
                }

                pub fn end(self, connection: &mut ::be_wasm_ops::Connection) {
                    connection.complete(self.0, ::be_wasm_ops::Outcome::ended());
                }
            }
        }
    });
    quote! {
        #(#handles)*

        pub enum Call {
            #(#cases,)*
        }

        impl ::core::fmt::Debug for Call {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match self {
                    #(#debugs)*
                }
            }
        }

        impl Call {
            pub fn accept(
                connection: &mut ::be_wasm_ops::Connection,
                started: ::be_wasm_ops::Started,
            ) -> ::core::option::Option<Self> {
                let mut started = started;
                Self::accept_in_place(connection, &mut started)
            }

            /// `accept`, leaving `started` with its caller, which sees its arguments zeroed
            /// wherever they may have held a secret: once decoded, and on every way the call is
            /// refused.
            #[doc(hidden)]
            pub fn accept_in_place(
                connection: &mut ::be_wasm_ops::Connection,
                started: &mut ::be_wasm_ops::Started,
            ) -> ::core::option::Option<Self> {
                let op = started.op;
                ::core::option::Option::Some(match started.method {
                    #(#arms)*
                    _ => {
                        started.scrub_args();
                        connection.complete(
                            op,
                            ::be_wasm_ops::Outcome::Err(::be_wasm_ops::OpError::Unsupported),
                        );
                        return ::core::option::Option::None;
                    }
                })
            }

            pub fn accepts(started: &::be_wasm_ops::Started) -> bool {
                false #(|| started.method == #accepted)*
            }

            pub fn refuse(
                self,
                error: ::be_wasm_ops::OpError,
            ) -> (::be_wasm_ops::OpId, ::be_wasm_ops::Outcome) {
                let op = match self {
                    #(#refusals,)*
                };
                (op, ::be_wasm_ops::Outcome::Err(error))
            }

            /// The op the call was started as, which its answer completes.
            pub fn op(&self) -> ::be_wasm_ops::OpId {
                match self {
                    #(#ops,)*
                }
            }
        }
    }
}

/// An export's arguments, decoded from `started`, bound by name, for `body`; refused as
/// unsupported when they do not decode.
fn decoding(method: &Method, body: TokenStream) -> TokenStream {
    let (constant, args) = (&method.constant, &method.args);
    let names = method.params.iter().map(|param| &param.name);
    let bound = method.params.iter().map(|param| &param.bound);
    let scrub = method
        .params
        .iter()
        .any(|param| param.secret)
        .then(|| quote!(started.scrub_args();));
    quote! {
        __args::#constant => ::core::option::Option::Some({
            let decoded = ::be_wasm_ops::decode::<
                ::be_wasm_ops::wire::Decoded<::be_wasm_ops::wire::Schema, __args::#args>,
            >(started.args())
            .map(|decoded| decoded.0);
            #scrub
            match decoded {
                ::core::option::Option::Some(__args::#args { #(#names: #bound),* }) => { #body }
                ::core::option::Option::None => ::be_wasm_ops::guest::Serve::Done(
                    ::be_wasm_ops::Outcome::Err(::be_wasm_ops::OpError::Unsupported),
                ),
            }
        }),
    }
}

/// An exported interface's guest side: `Guest`, a `Guest{Resource}` trait per resource, and
/// `dispatch`, which serves a call started on the guest.
fn exports(methods: &[Method], resources: &[Ident]) -> syn::Result<TokenStream> {
    let mut guest_items: Vec<TokenStream> = resources
        .iter()
        .map(|resource| {
            let bound = format_ident!("Guest{resource}");
            quote!(type #resource: #bound;)
        })
        .collect();
    let mut of_resource: Vec<(Ident, Vec<TokenStream>)> = resources
        .iter()
        .map(|resource| (resource.clone(), Vec::new()))
        .collect();
    let mut arms = Vec::new();
    for method in methods {
        let ident = &method.ident;
        let params: Vec<TokenStream> = method
            .params
            .iter()
            .map(|Param { name, ty, .. }| quote!(#name: #ty))
            .collect();
        let names: Vec<&Ident> = method.params.iter().map(|param| &param.bound).collect();
        let serve = |call: TokenStream| {
            quote! {
                let future = #call;
                ::be_wasm_ops::guest::Serve::Later(::std::boxed::Box::pin(async move {
                    ::be_wasm_ops::Outcome::Ok(::be_wasm_ops::wire::encode::<
                        ::be_wasm_ops::wire::Schema,
                        _,
                    >(&future.await).into())
                }))
            }
        };
        match (&method.answer, &method.resource) {
            (Answer::Stream(_), _) => {
                return Err(syn::Error::new(
                    Span::call_site(),
                    format!("{}: an exported stream is not supported", method.full),
                ));
            }
            (Answer::Call(ty), None) => {
                guest_items.push(quote! {
                    fn #ident(&self, #(#params),*) -> ::be_wasm_ops::guest::LocalFuture<#ty>;
                });
                arms.push(decoding(method, serve(quote!(guest.#ident(#(#names),*)))));
            }
            (Answer::Made, Some(resource)) => {
                let made = format_ident!("new_{}", snake(&resource.to_string()));
                let bound = format_ident!("Guest{resource}");
                guest_items.push(quote! {
                    fn #made(&self, resource: ::be_wasm_ops::OpId, #(#params),*) -> Self::#resource;
                });
                arms.push(decoding(
                    method,
                    quote! {
                        let instance = ::std::rc::Rc::new(guest.#made(started.op, #(#names),*));
                        let closing = ::std::rc::Rc::clone(&instance);
                        ::be_wasm_ops::guest::Serve::Resource {
                            instance,
                            on_drop: ::std::boxed::Box::new(move || #bound::on_drop(&*closing)),
                        }
                    },
                ));
            }
            (Answer::Call(ty), Some(resource)) => {
                if let Some((_, items)) = of_resource.iter_mut().find(|(name, _)| name == resource)
                {
                    items.push(quote! {
                        fn #ident(&self, #(#params),*) -> ::be_wasm_ops::guest::LocalFuture<#ty>;
                    });
                }
                let call = serve(quote!(this.#ident(#(#names),*)));
                arms.push(decoding(
                    method,
                    quote! {
                        match resources.get::<G::#resource>(started.parent) {
                            ::core::option::Option::Some(this) => { #call }
                            ::core::option::Option::None => ::be_wasm_ops::guest::Serve::Done(
                                ::be_wasm_ops::Outcome::Err(::be_wasm_ops::OpError::Canceled),
                            ),
                        }
                    },
                ));
            }
            (Answer::Made, None) => unreachable!("only a resource has a constructor"),
        }
    }
    let traits = of_resource.into_iter().map(|(resource, items)| {
        let bound = format_ident!("Guest{resource}");
        quote! {
            pub trait #bound: 'static {
                #(#items)*

                fn on_drop(&self) -> ::be_wasm_ops::guest::LocalFuture<()>;
            }
        }
    });
    Ok(quote! {
        pub trait Guest: 'static {
            #(#guest_items)*
        }

        #(#traits)*

        /// Serves `started` if it is a call of this interface, leaving it with its caller (to
        /// try another interface) when it is not.
        pub fn dispatch<G: Guest>(
            guest: &::std::rc::Rc<G>,
            resources: &::be_wasm_ops::guest::Resources<'_>,
            started: &mut ::be_wasm_ops::Started,
        ) -> ::core::option::Option<::be_wasm_ops::guest::Serve> {
            let _ = (guest, resources);
            match started.method {
                #(#arms)*
                _ => ::core::option::Option::None,
            }
        }
    })
}

/// An exported interface's host side: a function per call into the guest, answering a
/// `Ticket`, and a handle per resource with its constructor and methods.
fn embed_export(methods: &[Method], resources: &[Ident]) -> TokenStream {
    let schema = quote!(::be_wasm_ops::wire::Schema);
    let mut free = Vec::new();
    let mut of_resource: Vec<(Ident, Vec<TokenStream>)> = resources
        .iter()
        .map(|resource| (resource.clone(), Vec::new()))
        .collect();
    for method in methods {
        let ident = &method.ident;
        let params: Vec<TokenStream> = method
            .params
            .iter()
            .map(|Param { name, ty, .. }| quote!(#name: #ty))
            .collect();
        let args = construct(method);
        let described = as_method(method);
        let start = |parent: TokenStream| quote!(connection.start(#parent, #described, ::be_wasm_ops::encode(&#args)));
        match (&method.answer, &method.resource) {
            (Answer::Call(ty), None) => {
                let start = start(quote!(::core::option::Option::None));
                free.push(quote! {
                    pub fn #ident(
                        connection: &mut ::be_wasm_ops::Connection,
                        #(#params),*
                    ) -> ::be_wasm_ops::Ticket<#ty, #schema> {
                        ::be_wasm_ops::Ticket::new(#start)
                    }
                });
            }
            (Answer::Made, Some(resource)) => {
                let start = start(quote!(::core::option::Option::None));
                if let Some((_, items)) = of_resource.iter_mut().find(|(name, _)| name == resource)
                {
                    items.push(quote! {
                        pub fn #ident(connection: &mut ::be_wasm_ops::Connection, #(#params),*) -> Self {
                            Self(#start)
                        }
                    });
                }
            }
            (Answer::Call(ty), Some(resource)) => {
                let start = start(quote!(::core::option::Option::Some(self.0)));
                if let Some((_, items)) = of_resource.iter_mut().find(|(name, _)| name == resource)
                {
                    items.push(quote! {
                        pub fn #ident(
                            self,
                            connection: &mut ::be_wasm_ops::Connection,
                            #(#params),*
                        ) -> ::be_wasm_ops::Ticket<#ty, #schema> {
                            ::be_wasm_ops::Ticket::new(#start)
                        }
                    });
                }
            }
            // Refused by `exports`.
            (Answer::Stream(_), _) | (Answer::Made, None) => {}
        }
    }
    let structs = of_resource.into_iter().map(|(resource, items)| {
        quote! {
            #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
            pub struct #resource(::be_wasm_ops::OpId);

            impl #resource {
                #(#items)*

                pub fn from_op(op: ::be_wasm_ops::OpId) -> Self {
                    Self(op)
                }

                pub fn op(self) -> ::be_wasm_ops::OpId {
                    self.0
                }

                pub fn resource_drop(self, connection: &mut ::be_wasm_ops::Connection) {
                    connection.cancel(self.0);
                }
            }
        }
    });
    quote! {
        #(#free)*
        #(#structs)*
    }
}
