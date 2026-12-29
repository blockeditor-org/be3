//! Descriptors: what a type's bytes are, built from its members' types' descriptors, so the
//! type a field has is checked by its bytes rather than by how the source spells it.
//!
//! Every `Encode` type describes itself (`Encode::describe`): a type the format knows by its
//! structure (numbers, text, lists, options, maps, ...) as a `Shape`, and a struct, enum or
//! newtype as `Shape::Named`, its path, defined once in the `Descriptor` (so a recursive type is
//! described once). A frozen type's descriptor is recorded in its crate's `schema.frozen` and
//! every later build's is checked against it (`compatible`, crate::frozen).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::Encode;
use crate::wire::Wire;

/// The structure of a type's bytes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shape {
    /// Nothing: `()`, or a unit variant.
    Unit,
    Bool,
    Char,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    U128,
    I128,
    F32,
    F64,
    /// A number that is never zero.
    NonZero(Box<Shape>),
    /// UTF-8 text.
    Text,
    Uuid,
    /// A block reference (`Reference`).
    Reference,
    Duration,
    List(Box<Shape>),
    /// A list of exactly this many.
    Array(Box<Shape>, u32),
    Option(Box<Shape>),
    Map(Box<Shape>, Box<Shape>),
    Set(Box<Shape>),
    Tuple(Vec<Shape>),
    /// A value or an error: a message of one field, 1 for the value, 2 for the error.
    Result(Box<Shape>, Box<Shape>),
    /// A struct, enum or newtype, by its path (`crate::module::Type`, with its type arguments'
    /// shapes after it when it has any), which the descriptor defines.
    Named(String),
}

/// A struct's, enum's or newtype's members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Definition {
    Struct {
        /// Whether it keeps fields it does not know (a `#[schema(unknown)]` field).
        keeps_unknown: bool,
        fields: Vec<Member>,
    },
    Enum {
        growth: Growth,
        /// A unit variant is `Shape::Unit`, a struct variant a `Shape::Named` of the enum's path
        /// and the variant's name, `crate::module::Enum#Variant`, which no type's path can be.
        variants: Vec<Member>,
    },
    /// A struct of one unnamed field, encoded as that field.
    Newtype(Shape),
}

/// Whether a later build may add variants to an enum, and what becomes of one it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// `#[schema(closed)]`: it gains none.
    Never,
    /// `#[schema(grows)]`: its value is refused, and kept by what holds it.
    Refused,
    /// A `#[schema(unknown)]` case keeps it.
    Kept,
}

/// A field or variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: u32,
    pub name: String,
    /// `None` only for a member the lockfile retired, whose type the build no longer knows.
    pub shape: Option<Shape>,
    pub retired: bool,
    pub critical: bool,
    pub no_copy: bool,
    /// A field's `#[schema(default = ...)]`, or what a model's field reads as until it is set where
    /// its type does not tell, encoded; for a variant, whether it is the enum's
    /// default (an empty encoding).
    pub default: Option<Vec<u8>>,
}

impl Member {
    /// A member as the derive gives it, with no flags.
    pub fn new(id: u32, name: &str, shape: Shape) -> Self {
        Member {
            id,
            name: name.to_owned(),
            shape: Some(shape),
            retired: false,
            critical: false,
            no_copy: false,
            default: None,
        }
    }

    /// A member the lockfile retired.
    pub fn retired(id: u32, name: &str) -> Self {
        Member {
            shape: None,
            retired: true,
            ..Member::new(id, name, Shape::Unit)
        }
    }

    pub fn flagged(mut self, critical: bool, no_copy: bool) -> Self {
        self.critical = critical;
        self.no_copy = no_copy;
        self
    }

    pub fn with_default(mut self, default: Option<Vec<u8>>) -> Self {
        self.default = default;
        self
    }
}

/// Which encoding every value is written in. Raise it when the bytes of any value change without
/// its type changing (how a key is packed, a length written, a map ordered): a descriptor's text
/// begins with it, so whatever tells by that text whether another build's bytes are its own does.
pub(crate) const FORMAT: u32 = 2;

/// A type's shape and the definitions of every named type it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    pub root: Shape,
    pub definitions: BTreeMap<String, Definition>,
}

impl Descriptor {
    pub fn of<T: Encode + ?Sized>() -> Self {
        let mut describer = Describer::default();
        let root = T::describe(&mut describer);
        Descriptor {
            root,
            definitions: describer.definitions,
        }
    }

    /// `shape` with newtypes seen through, as their bytes are their field's.
    pub fn resolve<'a>(&'a self, mut shape: &'a Shape) -> &'a Shape {
        for _ in 0..=self.definitions.len() {
            match shape {
                Shape::Named(path) => match self.definitions.get(path) {
                    Some(Definition::Newtype(inner)) => shape = inner,
                    _ => return shape,
                },
                _ => return shape,
            }
        }
        shape
    }

    /// The wire type a value of `shape` is written with.
    pub fn wire(&self, shape: &Shape) -> Wire {
        match self.resolve(shape) {
            Shape::Unit => Wire::Empty,
            Shape::Bool | Shape::U8 | Shape::I8 => Wire::Fixed8,
            Shape::U16 | Shape::I16 => Wire::Fixed16,
            Shape::U32 | Shape::I32 | Shape::F32 | Shape::Char => Wire::Fixed32,
            Shape::U64 | Shape::I64 | Shape::F64 => Wire::Fixed64,
            Shape::U128 | Shape::I128 | Shape::Uuid => Wire::Fixed128,
            Shape::Reference => Wire::Reference,
            Shape::NonZero(inner) => self.wire(inner),
            Shape::Text => Wire::Bytes,
            Shape::List(item) | Shape::Array(item, _) => match self.resolve(item) {
                Shape::U8 => Wire::Bytes,
                item if item.packs() => Wire::Packed,
                _ => Wire::List,
            },
            Shape::Map(..) | Shape::Set(_) => Wire::List,
            Shape::Option(_)
            | Shape::Tuple(_)
            | Shape::Result(..)
            | Shape::Duration
            | Shape::Named(_) => Wire::Message,
        }
    }

    /// Whether a missing field of `shape` decodes (`Decode::OPTIONAL`).
    pub fn optional(&self, shape: &Shape) -> bool {
        self.optional_within(shape, &mut BTreeSet::new())
    }

    fn optional_within(&self, shape: &Shape, seen: &mut BTreeSet<String>) -> bool {
        match self.resolve(shape) {
            Shape::Reference | Shape::NonZero(_) | Shape::Array(..) | Shape::Result(..) => false,
            Shape::Tuple(items) => items.iter().all(|item| self.optional_within(item, seen)),
            Shape::Named(path) => {
                if !seen.insert(path.clone()) {
                    return false;
                }
                match self.definitions.get(path) {
                    Some(Definition::Struct { fields, .. }) => fields.iter().all(|field| {
                        field.retired
                            || field.default.is_some()
                            || field
                                .shape
                                .as_ref()
                                .is_some_and(|shape| self.optional_within(shape, seen))
                    }),
                    Some(Definition::Enum { variants, .. }) => {
                        variants.iter().any(|variant| variant.default.is_some())
                    }
                    Some(Definition::Newtype(_)) | None => false,
                }
            }
            _ => true,
        }
    }
}

impl Shape {
    /// Whether a list of it is packed numbers.
    fn packs(&self) -> bool {
        matches!(
            self,
            Shape::I8
                | Shape::U16
                | Shape::I16
                | Shape::U32
                | Shape::I32
                | Shape::U64
                | Shape::I64
                | Shape::U128
                | Shape::I128
                | Shape::F32
                | Shape::F64
                | Shape::Bool
                | Shape::Char
        )
    }

    /// An integer's signedness and width in bits.
    fn integer(&self) -> Option<(bool, u32)> {
        Some(match self {
            Shape::U8 => (false, 8),
            Shape::I8 => (true, 8),
            Shape::U16 => (false, 16),
            Shape::I16 => (true, 16),
            Shape::U32 => (false, 32),
            Shape::I32 => (true, 32),
            Shape::U64 => (false, 64),
            Shape::I64 => (true, 64),
            Shape::U128 => (false, 128),
            Shape::I128 => (true, 128),
            _ => return None,
        })
    }

    fn word(&self) -> Option<&'static str> {
        Some(match self {
            Shape::Unit => "()",
            Shape::Bool => "bool",
            Shape::Char => "char",
            Shape::U8 => "u8",
            Shape::I8 => "i8",
            Shape::U16 => "u16",
            Shape::I16 => "i16",
            Shape::U32 => "u32",
            Shape::I32 => "i32",
            Shape::U64 => "u64",
            Shape::I64 => "i64",
            Shape::U128 => "u128",
            Shape::I128 => "i128",
            Shape::F32 => "f32",
            Shape::F64 => "f64",
            Shape::Text => "text",
            Shape::Uuid => "uuid",
            Shape::Reference => "reference",
            Shape::Duration => "duration",
            _ => return None,
        })
    }

    /// A shape as `Display` writes it.
    pub fn parse(text: &str) -> Result<Shape, String> {
        let mut parser = Parser { text, at: 0 };
        let shape = parser.shape()?;
        if parser.at != text.len() {
            return Err(format!("not a shape: {text}"));
        }
        Ok(shape)
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(word) = self.word() {
            return f.write_str(word);
        }
        match self {
            Shape::NonZero(inner) => write!(f, "nonzero<{inner}>"),
            Shape::List(item) => write!(f, "[{item}]"),
            Shape::Array(item, length) => write!(f, "[{item}; {length}]"),
            Shape::Option(inner) => write!(f, "option<{inner}>"),
            Shape::Map(key, value) => write!(f, "map<{key}, {value}>"),
            Shape::Result(ok, err) => write!(f, "result<{ok}, {err}>"),
            Shape::Set(item) => write!(f, "set<{item}>"),
            Shape::Tuple(items) => {
                f.write_str("(")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str(")")
            }
            Shape::Named(path) => f.write_str(path),
            _ => unreachable!("every other shape is a word"),
        }
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn fail<T>(&self) -> Result<T, String> {
        Err(format!(
            "not a shape at `{}` in `{}`",
            self.rest(),
            self.text
        ))
    }

    fn eat(&mut self, token: &str) -> bool {
        if self.rest().starts_with(token) {
            self.at += token.len();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        if self.eat(token) { Ok(()) } else { self.fail() }
    }

    /// A path or word: letters, digits, `_`, `::` and a struct variant's `#`, then any `<...>`,
    /// kept as written.
    fn name(&mut self) -> &str {
        let start = self.at;
        let bytes = self.text.as_bytes();
        while self.at < bytes.len()
            && (bytes[self.at].is_ascii_alphanumeric()
                || bytes[self.at] == b'_'
                || bytes[self.at] == b':'
                || bytes[self.at] == b'#')
        {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    fn shape(&mut self) -> Result<Shape, String> {
        if self.eat("()") {
            return Ok(Shape::Unit);
        }
        if self.eat("[") {
            let item = Box::new(self.shape()?);
            if self.eat("; ") {
                let start = self.at;
                while self.rest().starts_with(|c: char| c.is_ascii_digit()) {
                    self.at += 1;
                }
                let length = self.text[start..self.at]
                    .parse()
                    .map_err(|_| format!("not a length in `{}`", self.text))?;
                self.expect("]")?;
                return Ok(Shape::Array(item, length));
            }
            self.expect("]")?;
            return Ok(Shape::List(item));
        }
        if self.eat("(") {
            let mut items = vec![self.shape()?];
            while self.eat(", ") {
                items.push(self.shape()?);
            }
            self.expect(")")?;
            return Ok(Shape::Tuple(items));
        }
        let start = self.at;
        let name = self.name().to_owned();
        if name.is_empty() {
            return self.fail();
        }
        let one = |parser: &mut Self| -> Result<Box<Shape>, String> {
            parser.expect("<")?;
            let inner = parser.shape()?;
            parser.expect(">")?;
            Ok(Box::new(inner))
        };
        let words = [
            Shape::Unit,
            Shape::Bool,
            Shape::Char,
            Shape::U8,
            Shape::I8,
            Shape::U16,
            Shape::I16,
            Shape::U32,
            Shape::I32,
            Shape::U64,
            Shape::I64,
            Shape::U128,
            Shape::I128,
            Shape::F32,
            Shape::F64,
            Shape::Text,
            Shape::Uuid,
            Shape::Reference,
            Shape::Duration,
        ];
        if let Some(word) = words.into_iter().find(|word| word.word() == Some(&*name)) {
            return Ok(word);
        }
        match &*name {
            "nonzero" => return Ok(Shape::NonZero(one(self)?)),
            "option" => return Ok(Shape::Option(one(self)?)),
            "set" => return Ok(Shape::Set(one(self)?)),
            "map" | "result" => {
                self.expect("<")?;
                let first = Box::new(self.shape()?);
                self.expect(", ")?;
                let second = Box::new(self.shape()?);
                self.expect(">")?;
                return Ok(match &*name {
                    "map" => Shape::Map(first, second),
                    _ => Shape::Result(first, second),
                });
            }
            _ => {}
        }
        if !name.contains("::") {
            return self.fail();
        }
        // A generic type's path holds its arguments as written.
        if self.rest().starts_with('<') {
            let mut depth = 0;
            for (offset, c) in self.rest().char_indices() {
                match c {
                    '<' => depth += 1,
                    '>' => {
                        depth -= 1;
                        if depth == 0 {
                            self.at += offset + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if depth != 0 {
                return self.fail();
            }
        }
        Ok(Shape::Named(self.text[start..self.at].to_owned()))
    }
}

/// Collects the definitions a type's descriptor needs, each once.
#[derive(Default)]
pub struct Describer {
    pub(crate) definitions: BTreeMap<String, Definition>,
    /// Being defined: a type that holds itself names itself.
    pending: BTreeSet<String>,
}

impl Describer {
    /// `Shape::Named(path)`, defined by `define` unless it is already (or is being). Members are
    /// kept in the order of their ids, so a descriptor says nothing of the order the source
    /// declares them in, which their encoding does not depend on.
    pub fn define(
        &mut self,
        path: String,
        define: impl FnOnce(&mut Describer) -> Definition,
    ) -> Shape {
        if !self.definitions.contains_key(&path) && self.pending.insert(path.clone()) {
            let mut definition = define(self);
            if let Definition::Struct {
                fields: members, ..
            }
            | Definition::Enum {
                variants: members, ..
            } = &mut definition
            {
                members.sort_by_key(|member| member.id);
            }
            self.pending.remove(&path);
            self.definitions.insert(path.clone(), definition);
        }
        Shape::Named(path)
    }

    /// The path of a type the derive describes: its module's, its name, and its type
    /// arguments' shapes.
    pub fn path(module: &str, name: &str, arguments: &[Shape]) -> String {
        if arguments.is_empty() {
            return format!("{module}::{name}");
        }
        let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
        format!("{module}::{name}<{}>", arguments.join(", "))
    }
}

/// Every reason `new` (a later build's descriptor of a frozen type) cannot read what `old` (the
/// one recorded when it froze, or last changed) wrote, or would write back what an older build
/// could not read. Empty when it can.
///
/// What may change: a member added that decodes when missing; a member retired that decodes
/// when missing in the older build; a variant added
/// to an enum that is not closed; a newtype for its field or back; a number widened within its signedness (an
/// `f32` to an `f64`), where an older build refuses the wider value rather than misreading it
/// (`Error::is_newer`, which tells each such refusal from damage), except inside a list whose items are not packed numbers; text read as bytes; an array read as
/// a list; a unit variant become a struct variant whose fields all decode when missing; and names.
pub fn compatible(old: &Descriptor, new: &Descriptor) -> Vec<String> {
    let mut compare = Compare {
        old,
        new,
        seen: BTreeSet::new(),
        errors: Vec::new(),
    };
    compare.shape(&old.root, &new.root, "", Items::No);
    compare.errors
}

/// Whether shapes compared are a list's or set's items.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Items {
    No,
    /// A list's or array's: packed numbers may widen.
    List,
    /// A set's: written as items of their wire type, which stays the same.
    Set,
}

struct Compare<'a> {
    old: &'a Descriptor,
    new: &'a Descriptor,
    seen: BTreeSet<(String, String)>,
    errors: Vec<String>,
}

impl Compare<'_> {
    fn refuse(&mut self, at: &str, old: &Shape, new: &Shape) {
        let at = if at.is_empty() { "the type" } else { at };
        self.errors
            .push(format!("{at} was `{old}` and cannot become `{new}`"));
    }

    /// Whether `new` reads what `old` wrote, as `items` of a list or set if they are.
    fn shape(&mut self, old: &Shape, new: &Shape, at: &str, items: Items) {
        let (old, new) = (self.old.resolve(old), self.new.resolve(new));
        if items != Items::No {
            // Items are read by the wire type their list names, so it stays the same, except
            // packed numbers, which a list of wider ones reads.
            let (old_wire, new_wire) = (self.old.wire(old), self.new.wire(new));
            let widened = items == Items::List
                && old.packs()
                && new.packs()
                && (matches!((old, new), (Shape::F32, Shape::F64))
                    || matches!(
                        (old.integer(), new.integer()),
                        (Some((a, x)), Some((b, y))) if a == b && x <= y
                    ));
            // How the list itself is written says its items' type too: packed, or one by one.
            let listed =
                |of: &Descriptor, item: &Shape| of.wire(&Shape::List(Box::new(item.clone())));
            let relisted = items == Items::List && listed(self.old, old) != listed(self.new, new);
            if relisted || old_wire != new_wire && !widened {
                return self.refuse(at, old, new);
            }
        }
        match (old, new) {
            (Shape::Named(a), Shape::Named(b)) => self.named(a, b, at),
            // A shape that holds others is compared through them, as a named one may change.
            _ if old.word().is_some() && old == new => {}
            (Shape::F32, Shape::F64) => {}
            (Shape::NonZero(a), Shape::NonZero(b)) => self.shape(a, b, at, Items::No),
            (Shape::NonZero(a), b) if b.integer().is_some() => self.shape(a, b, at, Items::No),
            (Shape::Text, Shape::List(item)) if **item == Shape::U8 => {}
            (Shape::List(a), Shape::List(b)) | (Shape::Array(a, _), Shape::List(b)) => {
                self.shape(a, b, &format!("{at}[]"), Items::List)
            }
            (Shape::Array(a, n), Shape::Array(b, m)) if n == m => {
                self.shape(a, b, &format!("{at}[]"), Items::List)
            }
            (Shape::Set(a), Shape::Set(b)) => self.shape(a, b, &format!("{at}[]"), Items::Set),
            (Shape::Option(a), Shape::Option(b)) => self.shape(a, b, &format!("{at}?"), Items::No),
            (Shape::Map(k, v), Shape::Map(l, w)) => {
                self.shape(k, l, &format!("{at} key"), Items::No);
                self.shape(v, w, &format!("{at} value"), Items::No);
            }
            (Shape::Result(a, b), Shape::Result(c, e)) => {
                self.shape(a, c, &format!("{at} ok"), Items::No);
                self.shape(b, e, &format!("{at} err"), Items::No);
            }
            (Shape::Tuple(a), Shape::Tuple(b)) if a.len() == b.len() => {
                for (index, (a, b)) in a.iter().zip(b).enumerate() {
                    self.shape(a, b, &format!("{at}.{index}"), Items::No);
                }
            }
            (Shape::Unit, b @ (Shape::Named(_) | Shape::Option(_))) if self.new.optional(b) => {
                if let Shape::Named(path) = b
                    && !matches!(
                        self.new.definitions.get(path),
                        Some(Definition::Struct { .. })
                    )
                {
                    return self.refuse(at, old, new);
                }
            }
            _ => match (old.integer(), new.integer()) {
                (Some((a, x)), Some((b, y))) if a == b && x <= y => {}
                _ => self.refuse(at, old, new),
            },
        }
    }

    fn named(&mut self, a: &str, b: &str, at: &str) {
        if !self.seen.insert((a.to_owned(), b.to_owned())) {
            return;
        }
        let at = if at.is_empty() {
            a.to_owned()
        } else {
            at.to_owned()
        };
        let (Some(old), Some(new)) = (self.old.definitions.get(a), self.new.definitions.get(b))
        else {
            self.errors
                .push(format!("{at}: no definition of {a} or {b}"));
            return;
        };
        match (old, new) {
            (
                Definition::Struct {
                    keeps_unknown: was_keeping,
                    fields: old,
                },
                Definition::Struct {
                    keeps_unknown,
                    fields: new,
                },
            ) => {
                if *was_keeping && !keeps_unknown {
                    self.errors.push(format!(
                        "{at} keeps fields it does not know, so it keeps its #[schema(unknown)] field: an older build writing it back would drop them"
                    ));
                }
                self.members(old, new, &at, true);
            }
            (
                Definition::Enum {
                    growth: was,
                    variants: old,
                },
                Definition::Enum {
                    growth,
                    variants: new,
                },
            ) => {
                if *was == Growth::Kept && *growth != Growth::Kept {
                    self.errors.push(format!(
                        "{at} keeps variants it does not know, so it keeps its #[schema(unknown)] case"
                    ));
                }
                let added = new
                    .iter()
                    .filter(|variant| !old.iter().any(|old| old.id == variant.id))
                    .map(|variant| variant.name.as_str())
                    .collect::<Vec<_>>();
                if *was == Growth::Never && !added.is_empty() {
                    self.errors.push(format!(
                        "{at} is #[schema(closed)], so an older build could not read a new variant ({})",
                        added.join(", ")
                    ));
                }
                let default = |variants: &[Member]| {
                    variants
                        .iter()
                        .find(|variant| variant.default.is_some())
                        .map(|variant| variant.id)
                };
                if default(old) != default(new) {
                    self.errors.push(format!(
                        "{at}'s default variant is what a missing field reads as, so it stays the same"
                    ));
                }
                self.members(old, new, &at, false);
            }
            _ => self.errors.push(format!(
                "{at} was {} and cannot become {}",
                kind(old),
                kind(new)
            )),
        }
    }

    fn members(&mut self, old: &[Member], new: &[Member], at: &str, fields: bool) {
        let joiner = if fields { "." } else { "::" };
        for was in old {
            let at = format!("{at}{joiner}{}", was.name);
            let Some(now) = new.iter().find(|now| now.id == was.id) else {
                self.errors.push(format!(
                    "{at} (id {}) is gone: retire it in schema.lock",
                    was.id
                ));
                continue;
            };
            if now.retired {
                // An older build reads data without it, so there it decodes when missing.
                let missing = was.retired
                    || was.default.is_some()
                    || !fields
                    || was
                        .shape
                        .as_ref()
                        .is_some_and(|shape| self.old.optional(shape));
                if !missing {
                    self.errors.push(format!(
                        "{at} was retired, but an older build cannot read data without it: it does not decode when missing there"
                    ));
                }
                continue;
            }
            if was.retired {
                self.errors.push(format!(
                    "{at} takes id {}, which was retired, so data that meant the old member would be read as the new",
                    was.id
                ));
                continue;
            }
            if (was.critical, was.no_copy) != (now.critical, now.no_copy) {
                self.errors.push(format!(
                    "{at} changed whether it is critical or no_copy, which an older build reads from its key"
                ));
            }
            if fields && was.default != now.default {
                self.errors.push(format!(
                    "{at}'s default is what an older build reads when it is missing, and what the data that never set it means, so it stays the same: give a new field the new default, or have an Option whose none is what the app picks"
                ));
            }
            if let (Some(a), Some(b)) = (&was.shape, &now.shape) {
                self.shape(a, b, &at, Items::No);
            }
        }
        for now in new
            .iter()
            .filter(|now| !old.iter().any(|was| was.id == now.id))
        {
            let decodes_missing = now.retired
                || now.default.is_some()
                || now
                    .shape
                    .as_ref()
                    .is_some_and(|shape| self.new.optional(shape));
            if fields && !decodes_missing {
                self.errors.push(format!(
                    "{at}.{} was added, so it must decode when missing: data written before it has none",
                    now.name
                ));
            }
            // Only a struct and a tuple are written also when all in them is as if missing.
            let always_written = now.default.is_none()
                && now
                    .shape
                    .as_ref()
                    .is_some_and(|shape| match self.new.resolve(shape) {
                        Shape::Tuple(_) => true,
                        Shape::Named(path) => {
                            matches!(
                                self.new.definitions.get(path),
                                Some(Definition::Struct { .. })
                            )
                        }
                        _ => false,
                    });
            if fields && !now.retired && now.critical && always_written {
                self.errors.push(format!(
                    "{at}.{} was added and is critical, yet a struct or a tuple is always written, so an older build would refuse whatever a newer one writes: make it an Option, none where it says nothing",
                    now.name
                ));
            }
        }
    }
}

fn kind(definition: &Definition) -> &'static str {
    match definition {
        Definition::Struct { .. } => "a struct",
        Definition::Enum { .. } => "an enum",
        Definition::Newtype(_) => "a newtype",
    }
}
