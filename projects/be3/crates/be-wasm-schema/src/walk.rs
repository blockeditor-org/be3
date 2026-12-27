//! Reading values without their schema: every value's wire type says what it is, so a message,
//! list or bytes a newer build wrote can still be walked.

use std::fmt::Write as _;

use crate::describe::{Definition, Descriptor, Member, Shape};
use crate::wire::{ItemsReader, Key, Reader, Reference, Value, Wire};
use crate::{Encode, Error};

/// Every block reference in `bytes` (as `encode` wrote them), in the order they are written,
/// wherever they are: in fields and lists, in fields no type knows.
pub fn references(bytes: &[u8]) -> Result<Vec<Reference>, Error> {
    let mut found = Vec::new();
    walk_fields(Reader::new(bytes), &mut |value, _| {
        if let Value::Reference(reference) = value {
            found.push(reference);
        }
    })?;
    Ok(found)
}

/// `bytes` (as `encode` wrote them) with each block reference `references` finds replaced by what
/// `map` makes of it. A reference is as long as any other, so nothing else moves; only a set or
/// map ordered by one is no longer canonical.
pub fn map_references(
    bytes: &[u8],
    mut map: impl FnMut(Reference) -> Reference,
) -> Result<Vec<u8>, Error> {
    let mut mapped = bytes.to_vec();
    let start = bytes.as_ptr() as usize;
    walk_fields(Reader::new(bytes), &mut |value, end| {
        if let Value::Reference(reference) = value {
            let end = end - start;
            mapped[end - reference.0.len()..end].copy_from_slice(&map(reference).0);
        }
    })?;
    Ok(mapped)
}

/// How many levels of messages and lists nest in the value `encode` wrote as `bytes`, that one
/// counted. Refuses what no walk gets through: a value cut short, a list that does not hold what
/// it claims, one nested past `MAX_DEPTH`, or a `Wire::Parts`, which only what saves a value in
/// parts writes.
pub fn levels(bytes: &[u8]) -> Result<u32, Error> {
    fn below(value: Value<'_>) -> Result<u32, Error> {
        let mut deepest = 0;
        match value {
            Value::Message(_) => {
                let mut reader = Reader::of(value)?;
                while !reader.is_empty() {
                    deepest = deepest.max(below(reader.field()?.1)?);
                }
            }
            // Its items take no bytes, so a few bytes may claim billions: nothing to step through.
            Value::List(items) if items.wire == Wire::Empty => ItemsReader::any(items)?.finish()?,
            Value::List(items) => {
                let mut items = ItemsReader::any(items)?;
                while let Some(item) = items.next() {
                    deepest = deepest.max(below(item?)?);
                }
                items.finish()?;
            }
            Value::Parts(_) => return Err(value.mismatch(Wire::Message)),
            _ => return Ok(0),
        }
        Ok(deepest + 1)
    }
    below(Value::outermost(bytes)?)
}

/// Visits the value of every field `reader` reads, and every value in it (`walk`).
fn walk_fields<'de>(
    mut reader: Reader<'de>,
    visit: &mut impl FnMut(Value<'de>, usize),
) -> Result<(), Error> {
    while !reader.is_empty() {
        let value = reader.field()?.1;
        walk(value, reader.address(), visit)?;
    }
    Ok(())
}

/// Visits `value`, whose bytes end at the address `end`, and every value in it, each with where
/// its bytes end.
fn walk<'de>(
    value: Value<'de>,
    end: usize,
    visit: &mut impl FnMut(Value<'de>, usize),
) -> Result<(), Error> {
    visit(value, end);
    match value {
        Value::Message(_) => walk_fields(Reader::of(value)?, visit)?,
        // As in `levels`.
        Value::List(items) if items.wire == Wire::Empty => ItemsReader::any(items)?.finish()?,
        Value::List(items) => {
            let mut items = ItemsReader::any(items)?;
            while let Some(item) = items.next() {
                walk(item?, items.address(), visit)?;
            }
            items.finish()?;
        }
        _ => {}
    }
    Ok(())
}

/// `bytes` (as `encode` wrote them) as text, one field a line: its id, its flags, and its value,
/// for looking at stored or sent bytes with no schema at hand.
pub fn dump(bytes: &[u8]) -> Result<String, Error> {
    let mut out = String::new();
    match Value::outermost(bytes)? {
        value @ (Value::Message(_) | Value::Empty) => dump_fields(value, 0, &mut out)?,
        value => dump_value(value, 0, &mut out)?,
    }
    Ok(keyless(out))
}

/// What was written after a key there is none of.
fn keyless(text: String) -> String {
    text.strip_prefix(": ")
        .map(ToOwned::to_owned)
        .unwrap_or(text)
}

fn dump_fields(message: Value<'_>, indent: usize, out: &mut String) -> Result<(), Error> {
    let mut reader = Reader::of(message)?;
    while !reader.is_empty() {
        let (key, value) = reader.field()?;
        let _ = write!(out, "{:indent$}{}", "", key_text(key));
        dump_value(value, indent, out)?;
    }
    Ok(())
}

fn key_text(key: Key) -> String {
    let mut text = key.id.to_string();
    if key.critical {
        text.push_str(" critical");
    }
    if key.no_copy {
        text.push_str(" no_copy");
    }
    text
}

fn dump_value(value: Value<'_>, indent: usize, out: &mut String) -> Result<(), Error> {
    match value {
        Value::Empty => out.push_str(": empty\n"),
        Value::Fixed8(value) => {
            let _ = writeln!(out, ": {value}");
        }
        Value::Fixed16(value) => {
            let _ = writeln!(out, ": {value}");
        }
        Value::Fixed32(value) => {
            let _ = writeln!(out, ": {value} ({:e})", f32::from_bits(value));
        }
        Value::Fixed64(value) => {
            let _ = writeln!(out, ": {value} ({:e})", f64::from_bits(value));
        }
        Value::Fixed128(value) => {
            let _ = writeln!(out, ": {value:#034x}");
        }
        Value::Reference(reference) => {
            let _ = writeln!(out, ": reference {}", hex(&reference.0));
        }
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => {
                let _ = writeln!(out, ": {text:?}");
            }
            Err(_) => {
                let _ = writeln!(
                    out,
                    ": {} bytes {}",
                    bytes.len(),
                    hex(&bytes[..bytes.len().min(32)])
                );
            }
        },
        Value::Message(_) => {
            out.push_str(": {\n");
            dump_fields(value, indent + 2, out)?;
            let _ = writeln!(out, "{:indent$}}}", "");
        }
        // As in `levels`.
        Value::List(items) if items.wire == Wire::Empty => {
            let _ = writeln!(out, ": [{} {:?}]", items.count, items.wire);
            ItemsReader::any(items)?.finish()?;
        }
        Value::List(items) => {
            let _ = writeln!(out, ": [{} {:?}", items.count, items.wire);
            let mut items = ItemsReader::any(items)?;
            while let Some(item) = items.next() {
                let _ = write!(out, "{:width$}-", "", width = indent + 2);
                dump_value(item?, indent + 2, out)?;
            }
            items.finish()?;
            let _ = writeln!(out, "{:indent$}]", "");
        }
        Value::Parts(parts) => {
            let _ = writeln!(out, ": in parts {}", hex(parts));
        }
        Value::Packed(packed) => {
            let _ = writeln!(
                out,
                ": {} {:?} {}",
                packed.bytes.len() / packed.number.size(),
                packed.number,
                hex(&packed.bytes[..packed.bytes.len().min(32)])
            );
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `bytes` (a value of `T`, as `encode` wrote it) as text, one field a line, named by `T`'s
/// descriptor: each field's name and id, each variant's name, text as text and numbers as their
/// type. What the descriptor does not know (fields a newer build added) is dumped as `dump`
/// does.
pub fn dump_as<T: Encode + ?Sized>(bytes: &[u8]) -> Result<String, Error> {
    let descriptor = Descriptor::of::<T>();
    let mut out = String::new();
    let value = Value::outermost(bytes)?;
    let mut typed = Typed {
        descriptor: &descriptor,
        out: &mut out,
    };
    let root = descriptor.resolve(&descriptor.root);
    if let Shape::Named(path) = root
        && let Some(Definition::Struct { fields, .. }) = descriptor.definitions.get(path)
    {
        typed.fields(value, fields, 0, false)?;
        return Ok(out);
    }
    typed.value(value, Some(root), 0)?;
    Ok(keyless(out))
}

struct Typed<'a> {
    descriptor: &'a Descriptor,
    out: &'a mut String,
}

impl Typed<'_> {
    /// Writes `value` after its key (or list dash), then a newline.
    fn value(
        &mut self,
        value: Value<'_>,
        shape: Option<&Shape>,
        indent: usize,
    ) -> Result<(), Error> {
        let Some(shape) = shape.map(|shape| self.descriptor.resolve(shape)) else {
            return dump_value(value, indent, self.out);
        };
        match (shape, value) {
            (_, Value::List(items)) if items.wire == Wire::Empty => {
                dump_value(value, indent, self.out)
            }
            (Shape::Named(path), _) => match self.descriptor.definitions.get(path) {
                Some(Definition::Struct { fields, .. }) => {
                    self.out.push_str(": {\n");
                    self.fields(value, fields, indent + 2, false)?;
                    let _ = writeln!(self.out, "{:indent$}}}", "");
                    Ok(())
                }
                Some(Definition::Enum { variants, .. }) => {
                    self.fields(value, variants, indent, true)
                }
                _ => dump_value(value, indent, self.out),
            },
            (Shape::Text, Value::Bytes(bytes)) => match std::str::from_utf8(bytes) {
                Ok(text) => {
                    let _ = writeln!(self.out, ": {text:?}");
                    Ok(())
                }
                Err(_) => dump_value(value, indent, self.out),
            },
            // Bytes as bytes, though they may happen to be text.
            (Shape::List(item) | Shape::Array(item, _), Value::Bytes(bytes))
                if **item == Shape::U8 =>
            {
                let _ = writeln!(
                    self.out,
                    ": {} bytes {}",
                    bytes.len(),
                    hex(&bytes[..bytes.len().min(32)])
                );
                Ok(())
            }
            (Shape::Bool, Value::Fixed8(byte)) => {
                let _ = writeln!(self.out, ": {}", byte != 0);
                Ok(())
            }
            (Shape::F32, Value::Fixed32(bits)) => {
                let _ = writeln!(self.out, ": {}", f32::from_bits(bits));
                Ok(())
            }
            (Shape::F64, Value::Fixed64(bits)) => {
                let _ = writeln!(self.out, ": {}", f64::from_bits(bits));
                Ok(())
            }
            (Shape::Char, Value::Fixed32(code)) => match char::from_u32(code) {
                Some(letter) => {
                    let _ = writeln!(self.out, ": {letter:?}");
                    Ok(())
                }
                None => dump_value(value, indent, self.out),
            },
            (
                shape,
                Value::Fixed8(_)
                | Value::Fixed16(_)
                | Value::Fixed32(_)
                | Value::Fixed64(_)
                | Value::Fixed128(_),
            ) if matches!(
                shape,
                Shape::I8 | Shape::I16 | Shape::I32 | Shape::I64 | Shape::I128
            ) =>
            {
                let _ = writeln!(self.out, ": {}", value.signed()?);
                Ok(())
            }
            (
                shape,
                Value::Fixed8(_)
                | Value::Fixed16(_)
                | Value::Fixed32(_)
                | Value::Fixed64(_)
                | Value::Fixed128(_),
            ) if matches!(
                shape,
                Shape::U8 | Shape::U16 | Shape::U32 | Shape::U64 | Shape::U128
            ) =>
            {
                let _ = writeln!(self.out, ": {}", value.unsigned()?);
                Ok(())
            }
            (Shape::Option(inner), Value::Message(_) | Value::Empty) => {
                let mut reader = Reader::of(value)?;
                if reader.is_empty() {
                    self.out.push_str(": none\n");
                    return Ok(());
                }
                let (key, held) = reader.field()?;
                if key.id != 1 || !reader.is_empty() {
                    return dump_value(value, indent, self.out);
                }
                self.out.push_str(": some");
                self.value(held, Some(inner), indent)
            }
            (Shape::List(item) | Shape::Array(item, _) | Shape::Set(item), Value::List(items)) => {
                let _ = writeln!(self.out, ": [{}", items.count);
                let mut items = ItemsReader::any(items)?;
                while let Some(each) = items.next() {
                    let _ = write!(self.out, "{:width$}-", "", width = indent + 2);
                    self.value(each?, Some(item), indent + 2)?;
                }
                items.finish()?;
                let _ = writeln!(self.out, "{:indent$}]", "");
                Ok(())
            }
            (Shape::Map(key, item), Value::List(items)) => {
                let entry = Shape::Tuple(vec![(**key).clone(), (**item).clone()]);
                let _ = writeln!(self.out, ": [{}", items.count);
                let mut items = ItemsReader::any(items)?;
                while let Some(each) = items.next() {
                    let _ = write!(self.out, "{:width$}-", "", width = indent + 2);
                    self.value(each?, Some(&entry), indent + 2)?;
                }
                items.finish()?;
                let _ = writeln!(self.out, "{:indent$}]", "");
                Ok(())
            }
            (Shape::Result(ok, err), Value::Message(_)) => {
                let members = [
                    Member::new(1, "ok", (**ok).clone()),
                    Member::new(2, "err", (**err).clone()),
                ];
                self.fields(value, &members, indent, true)
            }
            (Shape::Tuple(items), Value::Message(_) | Value::Empty) => {
                let members: Vec<Member> = items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| Member::new(at as u32 + 1, &at.to_string(), item.clone()))
                    .collect();
                self.out.push_str(": {\n");
                self.fields(value, &members, indent + 2, false)?;
                let _ = writeln!(self.out, "{:indent$}}}", "");
                Ok(())
            }
            _ => dump_value(value, indent, self.out),
        }
    }

    /// A message's fields, or an enum's one variant (`variant`), named by `members`.
    fn fields(
        &mut self,
        message: Value<'_>,
        members: &[Member],
        indent: usize,
        variant: bool,
    ) -> Result<(), Error> {
        let mut reader = Reader::of(message)?;
        while !reader.is_empty() {
            let (key, value) = reader.field()?;
            let member = members.iter().find(|member| member.id == key.id);
            if variant {
                self.out.push_str(": ");
            } else {
                let _ = write!(self.out, "{:indent$}", "");
            }
            match member {
                Some(member) => {
                    let _ = write!(self.out, "{} {}", member.name, key_text(key));
                }
                None => self.out.push_str(&key_text(key)),
            }
            // A field's `Some` is the field written, holding what the option holds.
            let shape = member
                .and_then(|member| member.shape.as_ref())
                .map(|shape| match self.descriptor.resolve(shape) {
                    Shape::Option(inner) if !variant => inner,
                    shape => shape,
                });
            match shape {
                Some(Shape::Unit) if variant => self.out.push('\n'),
                shape => self.value(value, shape, indent)?,
            }
        }
        Ok(())
    }
}
