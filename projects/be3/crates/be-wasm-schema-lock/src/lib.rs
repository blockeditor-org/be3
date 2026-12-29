//! `schema.lock`: the ids of a crate's `Schema` types (be-wasm-schema).
//!
//! The source says what a type is and whether it is frozen: every `Schema` type is marked
//! `#[schema(frozen)]` (no breaking changes) or `#[schema(unfrozen)]` (change it however it
//! needs). The lockfile says which id each field and variant has, so the source may reorder
//! them freely. ./scripts/verify rewrites the lockfile from the source and the lockfile before it
//! (`update`), and the derive numbers a type from the lockfile checked in (`numbered`) the same
//! way, so a build never waits for the lockfile to catch up.
//!
//! Every entry is updated incrementally, frozen or not: a member keeps its id while its name
//! stays, a new one takes the next unused id, and a removed one stays as `retired`, so its id is
//! never given again. The lockfile holds ids and names only: what a type's bytes are is its
//! compiled descriptor's to say (be-wasm-schema's `Descriptor`), which a frozen type's test
//! checks against what was recorded when it froze (`schema.frozen`). So for a frozen entry the
//! lockfile refuses only what concerns names and ids:
//!
//! - a frozen type marked unfrozen again, or removed;
//! - a frozen member removed or renamed without a hand edit here, so neither happens by
//!   accident: removing one means marking it `retired` (an API that forgot a field that meant
//!   something would answer wrongly rather than fail), and renaming one means renaming it;
//! - a retired name given again.
//!
//! What the format cannot carry is refused for every type, frozen or not (`describe`), and so is
//! an enum that does not say whether it may grow: enums are open by default, since hosts, apps
//! and servers ship separately, so each has a `#[schema(unknown)]` case that keeps variants it
//! does not know, unless `#[schema(closed)]` marks it one that never grows, or
//! `#[schema(grows)]` one refused with a variant this build does not know.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;

/// The lockfile's name, beside the crate's `Cargo.toml`.
pub const FILE: &str = "schema.lock";

/// The entry of the interfaces (`Kind::Interfaces`), in `INTERFACES_FILE`.
pub const INTERFACES: &str = "interfaces";

/// The lockfile numbering every interface of the repository, at its root: one numbering, so
/// interfaces of any crates served on one channel never share a method's id.
pub const INTERFACES_FILE: &str = "projects/be3/interfaces.lock";

/// The most methods an interface has: a method's id is its interface's id above sixteen bits of
/// its own.
pub const MAX_INTERFACE_MEMBERS: u32 = 0xffff;

/// The most interfaces `INTERFACES_FILE` numbers: the ids from `PROVISIONAL` up are for
/// interfaces it does not number yet (`interface_ids`), so a build between adding an interface
/// and the lockfile's update gives it an id no numbered interface has.
pub const MAX_INTERFACES: u32 = PROVISIONAL - 1;

/// The first id of an interface the lockfile does not number yet: its name's hash (FNV-1a) is
/// the rest, so two such interfaces of one crate are unlikely to share it.
pub const PROVISIONAL: u32 = 0x8000;

/// A protocol `#[interface]` defines, as its module says: its package and name, and each
/// method's lockfile name (`resource.method` for a resource's) with its parameters' names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    pub package: String,
    pub name: String,
    pub methods: Vec<(String, Vec<String>)>,
}

impl Interface {
    /// Its name in `INTERFACES_FILE`: `package/interface`.
    pub fn key(&self) -> String {
        format!("{}/{}", self.package, self.name)
    }
}

/// `name`'s FNV-1a hash.
fn fnv1a(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// `CamelCase` as `snake_case`, by heck's rule.
pub fn snake(name: &str) -> String {
    heck::ToSnakeCase::to_snake_case(name)
}

/// The name of the struct `#[interface]` carries `method`'s arguments in, from its lockfile
/// name: `shelf` and `book.read` give `ShelfBookReadArgs`.
pub fn args_name(interface: &str, method: &str) -> String {
    let mut out = String::new();
    for word in format!("{interface}_{method}").split(['_', '.']) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out.push_str("Args");
    out
}

fn has_attribute(attributes: &[syn::Attribute], name: &str) -> bool {
    attributes.iter().any(|attribute| {
        attribute
            .path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == name)
    })
}

/// `package = "..."` of `#[interface(..)]` among `attributes`.
fn package_of(attributes: &[syn::Attribute]) -> Option<String> {
    let attribute = attributes.iter().find(|attribute| {
        attribute
            .path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "interface")
    })?;
    let mut package = None;
    let _ = attribute.parse_nested_meta(|meta| {
        if meta.path.is_ident("package") {
            let value: syn::LitStr = meta.value()?.parse()?;
            package = Some(value.value());
        }
        Ok(())
    });
    package
}

/// The interface `module` defines, if it is marked `#[interface]`.
pub fn interface_of(module: &syn::ItemMod) -> Option<Interface> {
    if !has_attribute(&module.attrs, "interface") {
        return None;
    }
    let mut methods = Vec::new();
    for item in module.content.iter().flat_map(|(_, items)| items) {
        let syn::Item::Trait(item) = item else {
            continue;
        };
        let resource =
            has_attribute(&item.attrs, "resource").then(|| snake(&item.ident.to_string()));
        for member in &item.items {
            let syn::TraitItem::Fn(function) = member else {
                continue;
            };
            let name = function.sig.ident.to_string();
            let local = match &resource {
                Some(resource) => format!("{resource}.{name}"),
                None => name,
            };
            let params = function
                .sig
                .inputs
                .iter()
                .filter_map(|input| match input {
                    syn::FnArg::Typed(typed) => match &*typed.pat {
                        syn::Pat::Ident(name) => Some(name.ident.to_string()),
                        _ => None,
                    },
                    syn::FnArg::Receiver(_) => None,
                })
                .collect();
            methods.push((local, params));
        }
    }
    Some(Interface {
        package: package_of(&module.attrs).unwrap_or_default(),
        name: module.ident.to_string(),
        methods,
    })
}

/// What an interface adds to the lockfile: its entry, its methods' members, and an entry per
/// method's arguments' struct (`args_name`), its parameters the fields.
pub fn interface_entries(interface: &Interface) -> Vec<Described> {
    let mut all = vec![Described {
        name: interface.name.clone(),
        kind: Kind::Interface,
        frozen: false,
        members: interface
            .methods
            .iter()
            .map(|(local, _)| local.clone())
            .collect(),
    }];
    all.extend(interface.methods.iter().map(|(local, params)| Described {
        name: args_name(&interface.name, local),
        kind: Kind::Struct,
        frozen: false,
        members: params.clone(),
    }));
    all
}

/// The id of `interface` and of each of its methods, in its order: a method's id is the
/// interface's, from `interfaces` (`INTERFACES_FILE`), above sixteen bits of the method's own,
/// from its crate's `lock`. An interface `interfaces` does not number yet has a provisional id
/// (`PROVISIONAL`), which its update replaces.
pub fn interface_ids(
    interfaces: &Lock,
    lock: &Lock,
    interface: &Interface,
) -> Result<Vec<u32>, String> {
    if interface.name == INTERFACES {
        return Err(format!(
            "an interface is not named `{INTERFACES}`, which {INTERFACES_FILE} names the entry of the interfaces"
        ));
    }
    let key = interface.key();
    let id = match interfaces
        .types
        .get(INTERFACES)
        .and_then(|entry| entry.id(&key))
    {
        Some(id) if id >= PROVISIONAL => {
            return Err(format!(
                "{key}: {INTERFACES_FILE} numbers it {id}, which is not below {PROVISIONAL}, where provisional ids start"
            ));
        }
        Some(id) => id,
        None => PROVISIONAL | (fnv1a(&key) & (PROVISIONAL - 1)),
    };
    let mut errors = Vec::new();
    let entry = update_entry(
        lock.types.get(&interface.name),
        &interface_entries(interface)[0],
        &mut errors,
    );
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }

    interface
        .methods
        .iter()
        .map(|(local, _)| {
            let member = entry.id(local).expect("every method is numbered");
            match member <= MAX_INTERFACE_MEMBERS {
                true => Ok(id << 16 | member),
                false => Err(format!(
                    "{}: an interface has at most {MAX_INTERFACE_MEMBERS} methods",
                    interface.name
                )),
            }
        })
        .collect()
}

const HEADER: &str = "\
# Written by ./scripts/verify from this crate's Schema types (be-wasm-schema): the id of each
# field and variant. Rename a member of a frozen type here when you rename it in the source, and
# confirm a frozen member's removal by writing `retired` before its name.
";

const INTERFACES_HEADER: &str = "\
# Written by ./scripts/verify from every #[interface] in the repository (be-wasm-schema-lock):
# the id of each interface, by package/interface, above sixteen bits of which its methods' ids
# are. A removed interface is retired, and its id never given again.
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Struct,
    Enum,
    /// A struct with one unnamed field, encoded as that field.
    Newtype,
    /// A protocol `#[interface]` defines (be-wasm-interface): its members are its methods, a
    /// resource's named `resource.method`.
    Interface,
    /// The crate's interfaces, the one entry `INTERFACES`: each one's id, from which its
    /// methods' ids are made.
    Interfaces,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Struct => "struct",
            Kind::Enum => "enum",
            Kind::Newtype => "newtype",
            Kind::Interface => "interface",
            Kind::Interfaces => INTERFACES,
        }
    }
}

/// A member of a struct (a field) or an enum (a variant), as the lockfile keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: u32,
    pub name: String,
    pub retired: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// Set once frozen: the first id given after freezing. A member with this id or above was
    /// added to a frozen type, so it must decode when missing.
    pub frozen_from: Option<u32>,
    /// By id, retired ones included.
    pub members: Vec<Member>,
}

impl Entry {
    pub fn id(&self, name: &str) -> Option<u32> {
        self.members
            .iter()
            .find(|member| !member.retired && member.name == name)
            .map(|member| member.id)
    }

    /// The ids of the members retired, which a type's descriptor names so a frozen record can
    /// tell a retired member from one removed.
    pub fn retired(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|member| member.retired)
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen_from.is_some()
    }

    fn next(&self) -> u32 {
        self.members
            .iter()
            .map(|member| member.id)
            .max()
            .unwrap_or(0)
            + 1
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    /// By type name; a struct variant's fields are `Enum#Variant`, which no type's name can be.
    pub types: BTreeMap<String, Entry>,
}

impl Lock {
    pub fn parse(text: &str) -> Result<Lock, String> {
        let mut lock = Lock::default();
        let mut current: Option<(String, Entry)> = None;
        for (number, line) in text.lines().enumerate() {
            let fail = |what: &str| format!("{FILE}:{}: {what}: {line}", number + 1);
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(member) = line.strip_prefix("  ") {
                let Some((_, entry)) = current.as_mut() else {
                    return Err(fail("a member outside a type"));
                };
                if let Some(from) = member.strip_prefix("frozen from ") {
                    entry.frozen_from = Some(from.parse().map_err(|_| fail("not an id"))?);
                    continue;
                }
                let (id, rest) = member.split_once(' ').ok_or_else(|| fail("no id"))?;
                let id: u32 = id.parse().map_err(|_| fail("not an id"))?;
                let (retired, name) = match rest.strip_prefix("retired ") {
                    Some(name) => (true, name),
                    None => (false, rest),
                };
                let package = entry.kind == Kind::Interfaces;
                if name.is_empty()
                    || !name.chars().all(|c| {
                        c.is_alphanumeric()
                            || c == '_'
                            || c == '#'
                            || c == '.'
                            || (package && matches!(c, ':' | '/' | '-'))
                    })
                {
                    return Err(fail("not a member's name"));
                }
                if id == 0 || entry.members.iter().any(|member| member.id == id) {
                    return Err(fail("an id given twice, or zero"));
                }
                entry.members.push(Member {
                    id,
                    name: name.to_owned(),
                    retired,
                });
                continue;
            }
            if let Some((name, entry)) = current.take() {
                lock.insert(name, entry);
            }
            let (word, name) = match line {
                INTERFACES => (INTERFACES, INTERFACES),
                line => line.split_once(' ').ok_or_else(|| fail("not a type"))?,
            };
            let kind = match word {
                INTERFACES => Kind::Interfaces,
                "interface" => Kind::Interface,
                "struct" => Kind::Struct,
                "enum" => Kind::Enum,
                "newtype" => Kind::Newtype,
                _ => return Err(fail("not a type")),
            };
            let entry = Entry {
                kind,
                frozen_from: None,
                members: Vec::new(),
            };
            current = Some((name.to_owned(), entry));
        }
        if let Some((name, entry)) = current.take() {
            lock.insert(name, entry);
        }
        Ok(lock)
    }

    fn insert(&mut self, name: String, mut entry: Entry) {
        entry.members.sort_by_key(|member| member.id);
        self.types.insert(name, entry);
    }

    /// As `INTERFACES_FILE` holds it.
    pub fn to_interfaces_text(&self) -> String {
        self.to_text().replacen(HEADER, INTERFACES_HEADER, 1)
    }

    pub fn to_text(&self) -> String {
        let mut text = HEADER.to_owned();
        for (name, entry) in &self.types {
            text.push('\n');
            match entry.kind {
                Kind::Interfaces => {
                    let _ = writeln!(text, "{INTERFACES}");
                }
                kind => {
                    let _ = writeln!(text, "{} {name}", kind.word());
                }
            }
            if let Some(from) = entry.frozen_from {
                let _ = writeln!(text, "  frozen from {from}");
            }
            for member in &entry.members {
                let retired = if member.retired { "retired " } else { "" };
                let _ = writeln!(text, "  {} {retired}{}", member.id, member.name);
            }
        }
        text
    }
}

/// A `Schema` type as its source describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub name: String,
    pub kind: Kind,
    /// `#[schema(frozen)]`, or a struct variant of a frozen enum.
    pub frozen: bool,
    /// By name, in source order.
    pub members: Vec<String>,
}

/// Whether `attributes` hold `#[schema(word)]`.
pub fn has_schema_word(attributes: &[syn::Attribute], word: &str) -> bool {
    let mut found = false;
    for attribute in attributes {
        if attribute.path().is_ident("schema") {
            let _ = attribute.parse_nested_meta(|meta| {
                if meta.path.is_ident(word) {
                    found = true;
                }
                skip_value(&meta)
            });
        }
    }
    found
}

/// Reads past the value of `#[schema(key = value)]`, if `meta` has one: a type for `with`, an
/// expression otherwise.
fn skip_value(meta: &syn::meta::ParseNestedMeta) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        if meta.path.is_ident("with") {
            let _: syn::Type = meta.value()?.parse()?;
        } else {
            let _: syn::Expr = meta.value()?.parse()?;
        }
    }
    Ok(())
}

/// The expression of `#[schema(key = ...)]`, if `attributes` hold one; not for `with`, whose
/// value is a type (`schema_type`).
pub fn schema_value(attributes: &[syn::Attribute], key: &str) -> Option<syn::Expr> {
    let mut found = None;
    for attribute in attributes {
        if attribute.path().is_ident("schema") {
            let _ = attribute.parse_nested_meta(|meta| {
                if meta.path.is_ident(key) && !meta.path.is_ident("with") {
                    found = Some(meta.value()?.parse()?);
                    return Ok(());
                }
                skip_value(&meta)
            });
        }
    }
    found
}

/// The type of `#[schema(with = ...)]`, if `attributes` hold one: what the field is written as.
pub fn schema_with(attributes: &[syn::Attribute]) -> Option<syn::Type> {
    let mut found = None;
    for attribute in attributes {
        if attribute.path().is_ident("schema") {
            let _ = attribute.parse_nested_meta(|meta| {
                if meta.path.is_ident("with") {
                    found = Some(meta.value()?.parse()?);
                    return Ok(());
                }
                skip_value(&meta)
            });
        }
    }
    found
}

/// The expression of `#[schema(default = ...)]`, if `attributes` hold one.
pub fn schema_default(attributes: &[syn::Attribute]) -> Option<syn::Expr> {
    schema_value(attributes, "default")
}

/// The expression of `#[schema(secrecy = ...)]`, if `attributes` hold one: a
/// `fn(&Self) -> Secrecy` that says how secret a newtype's value is.
pub fn schema_secrecy(attributes: &[syn::Attribute]) -> Option<syn::Expr> {
    schema_value(attributes, "secrecy")
}

/// Whether `attributes` derive `Schema`, or be-block-model's `Model`, whose fields are numbered
/// as a `Schema` struct's are (by any path ending in either).
pub fn derives_schema(attributes: &[syn::Attribute]) -> bool {
    let mut found = false;
    for attribute in attributes {
        if attribute.path().is_ident("derive") {
            let _ =
                attribute.parse_nested_meta(|meta| {
                    if meta.path.segments.last().is_some_and(|segment| {
                        segment.ident == "Schema" || segment.ident == "Model"
                    }) {
                        found = true;
                    }
                    Ok(())
                });
        }
    }
    found
}

/// Tokens as messages show them: spaces only between words, after commas and semicolons, and
/// before a bracket that follows a word.
pub fn tokens_text(tokens: TokenStream) -> String {
    fn walk(tokens: TokenStream, out: &mut String, word: &mut bool) {
        for token in tokens {
            match token {
                TokenTree::Ident(ident) => {
                    if *word {
                        out.push(' ');
                    }
                    out.push_str(&ident.to_string());
                    *word = true;
                }
                TokenTree::Literal(literal) => {
                    if *word {
                        out.push(' ');
                    }
                    out.push_str(&literal.to_string());
                    *word = true;
                }
                TokenTree::Punct(punct) => {
                    out.push(punct.as_char());
                    if matches!(punct.as_char(), ',' | ';') {
                        out.push(' ');
                    }
                    *word = false;
                }
                TokenTree::Group(group) => {
                    let (open, close) = match group.delimiter() {
                        Delimiter::Parenthesis => ("(", ")"),
                        Delimiter::Bracket => ("[", "]"),
                        Delimiter::Brace => ("{", "}"),
                        Delimiter::None => ("", ""),
                    };
                    if *word && group.delimiter() == Delimiter::Bracket {
                        out.push(' ');
                    }
                    out.push_str(open);
                    *word = false;
                    walk(group.stream(), out, word);
                    out.push_str(close);
                    *word = false;
                }
            }
        }
    }
    let mut out = String::new();
    walk(tokens, &mut out, &mut false);
    out
}

/// A type as messages show it.
pub fn shape_of(ty: &syn::Type) -> String {
    tokens_text(ty.to_token_stream())
}

/// Refuses a struct numbered `entry` that an older build would write back without what a newer one
/// gave it. A frozen one keeps the fields it does not know, or says why it need not:
/// `drops_unknown = "..."`, as no build writes back what another wrote, or `gains_critical`, as each
/// field it gains is critical, so an older build refuses it whole. One marked `never_critical` is
/// read by every build for good. (A `Model` keeps them on its object, and is not asked.)
pub fn keeps_what_it_gains(input: &syn::DeriveInput, entry: &Entry) -> Result<(), String> {
    let syn::Data::Struct(syn::DataStruct {
        fields: syn::Fields::Named(fields),
        ..
    }) = &input.data
    else {
        return Ok(());
    };
    let name = &input.ident;
    let says = |word| has_schema_word(&input.attrs, word);
    let gains_critical = says("gains_critical");
    for field in &fields.named {
        let critical = has_schema_word(&field.attrs, "critical");
        let member = field
            .ident
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        if critical && says("never_critical") {
            return Err(format!(
                "{name}.{member}: every build reads a {name}, whatever a newer one put in it (#[schema(never_critical)]), so none of its fields is #[schema(critical)]"
            ));
        }
        let gained =
            (entry.id(&member).zip(entry.frozen_from)).is_some_and(|(id, from)| id >= from);
        if gained && gains_critical && !critical {
            return Err(format!(
                "{name}.{member}: an older build writes a {name} back without it (#[schema(gains_critical)]), so mark it #[schema(critical)], which has such a build refuse the {name}"
            ));
        }
    }
    let keeps = fields
        .named
        .iter()
        .any(|field| has_schema_word(&field.attrs, "unknown"));
    let says_why = gains_critical || schema_value(&input.attrs, "drops_unknown").is_some();
    match says("frozen") && !keeps && !says_why {
        false => Ok(()),
        true => Err(format!(
            "{name}: a frozen struct an older build writes back loses the fields it has gained by then: give it a #[schema(unknown)] rest: Unknown field, mark it #[schema(gains_critical)] so that such a build refuses it, or say why no build writes back what another wrote, #[schema(drops_unknown = \"it is made once\")]"
        )),
    }
}

/// What `input` is, refused where the format cannot carry it: a type marked neither frozen nor
/// unfrozen (or both), with const generics or more than one lifetime, a tuple struct or variant
/// of more than one field, more than one unknown case or field, a default case that carries
/// data, a pointer-sized integer, or an enum that does not say whether it may grow, and what
/// becomes of a variant it does not know. A struct variant adds an entry of its own, `Enum#Variant`, after
/// its enum.
pub fn describe(input: &syn::DeriveInput) -> Result<Vec<Described>, String> {
    let name = input.ident.to_string();
    let frozen = has_schema_word(&input.attrs, "frozen");
    if frozen == has_schema_word(&input.attrs, "unfrozen") {
        return Err(format!(
            "{name}: a Schema type says whether it is #[schema(frozen)] (no breaking changes: older builds keep reading it) or #[schema(unfrozen)] (change it however it needs)"
        ));
    }
    let generics = &input.generics.params;
    let lifetimes = input.generics.lifetimes().count();
    if lifetimes > 1
        || generics
            .iter()
            .any(|param| matches!(param, syn::GenericParam::Const(_)))
    {
        return Err(format!(
            "{name}: a Schema type takes at most one lifetime, and no const parameters"
        ));
    }
    let portable = |ty: &syn::Type, of: &str| -> Result<(), String> {
        let shape = shape_of(ty);
        let mut words = shape.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        if let Some(word) = words.find(|word| matches!(*word, "usize" | "isize")) {
            return Err(format!(
                "{of}: {word} is as wide as a pointer, which differs between wasm32 and 64-bit hosts; use a fixed-size integer (u32, u64)"
            ));
        }
        Ok(())
    };
    let fields = |fields: &syn::FieldsNamed, of: &str| -> Result<Vec<String>, String> {
        let mut members = Vec::new();
        let mut unknown = 0;
        for field in &fields.named {
            if has_schema_word(&field.attrs, "unknown") {
                unknown += 1;
                continue;
            }
            let ident = field
                .ident
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            // A field written through another type (`with`) is that type on the wire.
            if schema_with(&field.attrs).is_none() {
                portable(&field.ty, &format!("{of}.{ident}"))?;
            } else if schema_default(&field.attrs).is_some() {
                return Err(format!(
                    "{of}.{ident}: a field written #[schema(with = ...)] takes its default from that type, not #[schema(default = ...)]"
                ));
            }
            members.push(ident);
        }
        if unknown > 1 {
            return Err(format!("{of}: at most one field keeps unknown fields"));
        }
        Ok(members)
    };
    let plain = |name: String, kind, members| Described {
        name,
        kind,
        frozen,
        members,
    };
    match &input.data {
        syn::Data::Struct(data) => match &data.fields {
            syn::Fields::Named(named) => {
                let members = fields(named, &name)?;
                Ok(vec![plain(name, Kind::Struct, members)])
            }
            syn::Fields::Unit => Ok(vec![plain(name, Kind::Struct, Vec::new())]),
            syn::Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => {
                if schema_with(&unnamed.unnamed[0].attrs).is_some() {
                    return Err(format!(
                        "{name}: a struct written as its one unnamed field takes no `with`; hold the type it is written as"
                    ));
                }
                portable(&unnamed.unnamed[0].ty, &name)?;
                Ok(vec![plain(name, Kind::Newtype, Vec::new())])
            }
            syn::Fields::Unnamed(_) => Err(format!(
                "{name}: a tuple struct of more than one field has no names to number; name its fields"
            )),
        },
        syn::Data::Enum(data) => {
            let mut members = Vec::new();
            let mut nested = Vec::new();
            let mut unknown = 0;
            let mut defaults = 0;
            for variant in &data.variants {
                let variant_name = variant.ident.to_string();
                let of = format!("{name}::{variant_name}");
                if has_schema_word(&variant.attrs, "default") {
                    defaults += 1;
                    if !matches!(variant.fields, syn::Fields::Unit) {
                        return Err(format!("{of}: only a unit variant can be the default"));
                    }
                }
                if has_schema_word(&variant.attrs, "unknown") {
                    unknown += 1;
                    continue;
                }
                match &variant.fields {
                    syn::Fields::Unit => {}
                    syn::Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => {
                        if schema_with(&unnamed.unnamed[0].attrs).is_none() {
                            portable(&unnamed.unnamed[0].ty, &of)?;
                        }
                    }
                    syn::Fields::Unnamed(_) => {
                        return Err(format!(
                            "{of}: a variant of more than one unnamed field has no names to number; make it a struct variant"
                        ));
                    }
                    syn::Fields::Named(named) => {
                        let fields = fields(named, &of)?;
                        nested.push(plain(
                            format!("{name}#{variant_name}"),
                            Kind::Struct,
                            fields,
                        ));
                    }
                }
                members.push(variant_name);
            }
            if unknown > 1 || defaults > 1 {
                return Err(format!(
                    "{name}: at most one variant keeps unknown variants, and at most one is the default"
                ));
            }
            let closed = has_schema_word(&input.attrs, "closed");
            let grows = has_schema_word(&input.attrs, "grows");
            if usize::from(closed) + usize::from(grows) + unknown > 1 {
                return Err(format!(
                    "{name}: an enum is one of #[schema(closed)], #[schema(grows)] or with a #[schema(unknown)] case"
                ));
            }
            if !closed && !grows && unknown == 0 {
                return Err(format!(
                    "{name}: an enum says whether a later build may add variants, since hosts, apps and servers ship separately: give it a #[schema(unknown)] Other(UnknownVariant) case, which keeps those an older build does not know, or mark it #[schema(grows)] if whatever holds it keeps a value it cannot read (a model's register or map entry, signed bytes) or makes it again, or #[schema(closed)] if it must never grow"
                ));
            }
            let mut all = vec![plain(name, Kind::Enum, members)];
            all.extend(nested);
            Ok(all)
        }
        syn::Data::Union(_) => Err(format!("{name}: a union cannot be a Schema type")),
    }
}

/// `now`'s entry, from `old` (the lockfile's before the change). What a frozen entry cannot
/// take is added to `errors`.
pub fn update_entry(old: Option<&Entry>, now: &Described, errors: &mut Vec<String>) -> Entry {
    let key = &now.name;
    let was_frozen = old.is_some_and(Entry::is_frozen);
    if was_frozen && !now.frozen {
        errors.push(format!(
            "{key} is frozen in {FILE}, but is marked #[schema(unfrozen)]: a frozen type stays frozen"
        ));
    }
    // A type that becomes another kind starts its ids again; for a frozen one its descriptor
    // refuses that (its frozen record's check).
    let old = old.filter(|old| old.kind == now.kind);
    let mut next = old.map_or(1, Entry::next);
    let mut members = Vec::new();
    let old_members = old.map_or(&[][..], |old| &old.members);
    for name in &now.members {
        let kept = old_members
            .iter()
            .find(|member| !member.retired && &member.name == name);
        let id = match kept {
            Some(kept) => kept.id,
            None => {
                if was_frozen
                    && let Some(retired) = old_members.iter().find(|member| &member.name == name)
                {
                    errors.push(format!(
                        "{key}.{name} names member {} of a frozen type, which {FILE} retired: give the new member another name, so data that meant the old one is not read as the new one",
                        retired.id
                    ));
                }
                next += 1;
                next - 1
            }
        };
        members.push(Member {
            id,
            name: name.clone(),
            retired: false,
        });
    }
    for member in old_members {
        if member.retired {
            members.push(member.clone());
        } else if !now.members.contains(&member.name) {
            if was_frozen {
                errors.push(format!(
                    "{key}.{name} is frozen and no longer in the source: if it was renamed, rename it in {FILE} too; if it was removed, confirm it there by writing `{id} retired {name}` in place of `{id} {name}`",
                    name = member.name,
                    id = member.id,
                ));
            }
            members.push(Member {
                retired: true,
                ..member.clone()
            });
        }
    }
    members.sort_by_key(|member| member.id);
    let frozen_from = match old.and_then(|old| old.frozen_from) {
        Some(from) => Some(from),
        None if now.frozen => Some(next),
        None => None,
    };
    Entry {
        kind: now.kind,
        frozen_from,
        members,
    }
}

/// The file of a crate's frozen types' records (be-wasm-schema's frozen.rs), beside its
/// lockfile.
pub const FROZEN_FILE: &str = "schema.frozen";

/// Whether `lock` says that the type named `name` is frozen, as its test checks.
pub fn locked_frozen(lock: &Lock, name: &str) -> bool {
    lock.types.get(name).is_some_and(Entry::is_frozen)
}

/// The record of the type named `name` in `text`, a `schema.frozen`: the lines from its
/// `frozen` line to the next record's.
pub fn frozen_record(text: &str, name: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("frozen ") {
            if found.is_some() {
                break;
            }
            if path.rsplit("::").next() == Some(name) {
                found = Some(String::new());
            }
        }
        if let Some(record) = &mut found {
            record.push_str(line);
            record.push('\n');
        }
    }
    found
}

/// A file beside the `Cargo.toml` of the crate a derive runs in, or `None` when there is none.
pub fn read_beside(file: &str) -> Result<Option<String>, String> {
    let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") else {
        return Ok(None);
    };
    let path = std::path::Path::new(&root).join(file);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// The entries the derive numbers `input` by: the lockfile's, updated as ./scripts/verify will
/// update them, so the ids it gives are the ones the next lockfile holds.
pub fn numbered(
    input: &syn::DeriveInput,
    lock: &Lock,
) -> Result<Vec<(Described, Entry)>, Vec<String>> {
    let described = describe(input).map_err(|error| vec![error])?;
    let mut errors = Vec::new();
    let entries = described
        .into_iter()
        .map(|now| {
            let entry = update_entry(lock.types.get(&now.name), &now, &mut errors);
            (now, entry)
        })
        .collect();
    if errors.is_empty() {
        Ok(entries)
    } else {
        Err(errors)
    }
}

/// One Rust file of the crate, by its path in it.
pub struct Source<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

/// The crate's lockfile after a change: `old` updated from every `Schema` type in `sources`.
/// Fails with every reason a frozen type refuses the change.
pub fn update(sources: &[Source], old: &Lock) -> Result<Lock, Vec<String>> {
    let mut errors = Vec::new();
    let mut found: Vec<(Described, &str)> = Vec::new();
    for source in sources {
        let file = match syn::parse_file(source.text) {
            Ok(file) => file,
            Err(error) => {
                errors.push(format!("{}: {error}", source.path));
                continue;
            }
        };
        let mut inputs = Vec::new();
        let mut interfaces = Vec::new();
        collect(&file.items, &mut inputs, &mut interfaces);
        for interface in &interfaces {
            found.extend(
                interface_entries(interface)
                    .into_iter()
                    .map(|d| (d, source.path)),
            );
        }
        for input in inputs {
            match describe(&input) {
                Ok(described) => {
                    found.extend(described.into_iter().map(|d| (d, source.path)));
                }
                Err(error) => errors.push(format!("{}: {error}", source.path)),
            }
        }
    }
    let mut lock = Lock::default();
    let mut paths: BTreeMap<&str, &str> = BTreeMap::new();
    for (described, path) in &found {
        if let Some(first) = paths.insert(&described.name, path) {
            let found = if first == *path {
                format!("twice in {path}")
            } else {
                format!("in both {first} and {path}")
            };
            errors.push(format!(
                "{} is a Schema type {found}: a crate's Schema types have one name each, as its {FILE} and {FROZEN_FILE} key them by name",
                described.name
            ));
            continue;
        }
        let entry = update_entry(old.types.get(&described.name), described, &mut errors);
        lock.types.insert(described.name.clone(), entry);
    }
    for (name, entry) in &old.types {
        let parent = name.split_once('#').map(|(parent, _)| parent);
        let gone = !lock.types.contains_key(name)
            && parent.is_none_or(|parent| !lock.types.contains_key(parent));
        if gone && entry.is_frozen() {
            errors.push(format!(
                "{name} is frozen in {FILE} and no longer in the source: if it was renamed, rename it in {FILE} too; a frozen type is never removed"
            ));
        }
    }
    if errors.is_empty() {
        Ok(lock)
    } else {
        errors.sort();
        errors.dedup();
        Err(errors)
    }
}

/// `INTERFACES_FILE` as `interfaces`, every interface of the repository, make it from `old`:
/// a new one numbered, a removed one retired, its id never given again.
pub fn update_interfaces(interfaces: &[Interface], old: &Lock) -> Result<Lock, Vec<String>> {
    let mut errors = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for interface in interfaces {
        let key = interface.key();
        if interface.package.is_empty() {
            errors.push(format!("{}: #[interface] names no package", interface.name));
        }
        if keys.contains(&key) {
            errors.push(format!(
                "{key} is defined twice: an interface has one name in the repository"
            ));
        }
        keys.push(key);
    }
    keys.sort();
    let entry = update_entry(
        old.types.get(INTERFACES),
        &Described {
            name: INTERFACES.to_owned(),
            kind: Kind::Interfaces,
            frozen: false,
            members: keys,
        },
        &mut errors,
    );
    if entry.next() > MAX_INTERFACES + 1 {
        errors.push(format!(
            "{INTERFACES_FILE} numbers at most {MAX_INTERFACES} interfaces"
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut lock = Lock::default();
    if !entry.members.is_empty() {
        lock.types.insert(INTERFACES.to_owned(), entry);
    }
    Ok(lock)
}

/// Every interface `sources` define (`interface_of`).
pub fn interfaces_in(sources: &[Source]) -> Result<Vec<Interface>, Vec<String>> {
    let mut interfaces = Vec::new();
    let mut errors = Vec::new();
    for source in sources {
        if !source.text.contains("interface(") {
            continue;
        }
        match syn::parse_file(source.text) {
            Ok(file) => {
                let mut types = Vec::new();
                collect(&file.items, &mut types, &mut interfaces);
            }
            Err(error) => errors.push(format!("{}: {error}", source.path)),
        }
    }
    match errors.is_empty() {
        true => Ok(interfaces),
        false => Err(errors),
    }
}

fn collect(items: &[syn::Item], out: &mut Vec<syn::DeriveInput>, interfaces: &mut Vec<Interface>) {
    for item in items {
        match item {
            syn::Item::Struct(item) if derives_schema(&item.attrs) => {
                out.push(item.clone().into());
            }
            syn::Item::Enum(item) if derives_schema(&item.attrs) => {
                out.push(item.clone().into());
            }
            syn::Item::Mod(module) => {
                interfaces.extend(interface_of(module));
                if let Some((_, items)) = &module.content {
                    collect(items, out, interfaces);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
