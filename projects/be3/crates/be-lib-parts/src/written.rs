//! Content's stored form as it crosses a protocol: the bytes of its new parts and its shape in
//! pre-order, a part kept as it is named by its ref (`Part::Reused`). A type module hands its
//! writes to the host in it, and an editor the content it hands the host.

use be_wasm_password::HoldsSecrets;

use crate::{Part, PartRef};

/// One part of a written form, in pre-order: a part of its next this-many bytes, a node, or a
/// saved part kept as it is, whose bytes the form leaves out (`be_block::Loads::FirstPart`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum WrittenPart {
    Bytes(u32),
    Node(WrittenNode),
    Reused(PartRef),
}

/// A node holding the next this-many parts, and the blocks it references
/// itself (not its parts').
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct WrittenNode {
    pub parts: u32,
    pub references: Vec<uuid::Uuid>,
}

/// `part` as a written form: the bytes of its new parts, and its shape in pre-order, a `Reused`
/// part kept by its ref. None only for a part too long to describe.
pub fn written_shape(part: &Part<'_>) -> Option<(Vec<u8>, Vec<WrittenPart>)> {
    let mut bytes = Vec::new();
    let mut shape = Vec::new();
    shape_into(part, &mut bytes, &mut shape)?;
    Some((bytes, shape))
}

fn shape_into(part: &Part<'_>, bytes: &mut Vec<u8>, shape: &mut Vec<WrittenPart>) -> Option<()> {
    match part {
        Part::Bytes(held) => {
            shape.push(WrittenPart::Bytes(u32::try_from(held.len()).ok()?));
            bytes.extend_from_slice(held);
        }
        Part::Reused(part) => shape.push(WrittenPart::Reused(*part)),
        Part::Node { parts, references } => {
            shape.push(WrittenPart::Node(WrittenNode {
                parts: u32::try_from(parts.len()).ok()?,
                references: references.clone(),
            }));
            for part in parts {
                shape_into(part, bytes, shape)?;
            }
        }
    }
    Some(())
}

/// The parts a written form's `bytes` are saved in, from its `shape`; one part when the shape is
/// empty or doesn't match the bytes.
pub fn written_parts<'a>(bytes: &'a [u8], shape: &[WrittenPart]) -> Part<'a> {
    let mut at = 0;
    let mut shape = shape.iter();
    match take_part(bytes, &mut at, &mut shape, 0) {
        Some(part) if at == bytes.len() && shape.next().is_none() => part,
        _ => Part::from(bytes),
    }
}

fn take_part<'a>(
    bytes: &'a [u8],
    at: &mut usize,
    shape: &mut std::slice::Iter<'_, WrittenPart>,
    depth: usize,
) -> Option<Part<'a>> {
    match shape.next()? {
        WrittenPart::Bytes(length) => {
            let end = at.checked_add(usize::try_from(*length).ok()?)?;
            let part = bytes.get(*at..end)?;
            *at = end;
            Some(Part::from(part))
        }
        WrittenPart::Node(node) if depth < 64 => {
            let mut parts = Vec::new();
            for _ in 0..node.parts {
                parts.push(take_part(bytes, at, shape, depth + 1)?);
            }
            Some(Part::Node {
                parts,
                references: node.references.clone(),
            })
        }
        WrittenPart::Node(_) => None,
        WrittenPart::Reused(part) => Some(Part::Reused(*part)),
    }
}

/// Content in its written form, as an editor hands it to the host to make or write a block
/// (`blocks.create-block`, `blocks.write-content`): the bytes of its new parts and its shape
/// (`written_shape`). A part it reuses (a dropped file the host stored, say) travels by its ref
/// alone; an empty shape saves the bytes as one part.
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct WrittenContent {
    pub bytes: Vec<u8>,
    pub parts: Vec<WrittenPart>,
    /// Whether its kind holds secrets (`BlockContent::written` says).
    pub secrets: HoldsSecrets,
}

impl WrittenContent {
    /// `bytes` saved as one part.
    pub fn whole(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            parts: Vec::new(),
            secrets: HoldsSecrets(false),
        }
    }

    /// `part` in its written form, or none for a part too long to describe.
    pub fn of(part: &Part<'_>) -> Option<Self> {
        written_shape(part).map(|(bytes, parts)| Self {
            bytes,
            parts,
            secrets: HoldsSecrets(false),
        })
    }

    /// The parts it is saved in (`written_parts`).
    pub fn part(&self) -> Part<'_> {
        written_parts(&self.bytes, &self.parts)
    }

    /// The parts it reuses by their refs.
    pub fn reused(&self) -> impl Iterator<Item = PartRef> + '_ {
        self.parts.iter().filter_map(|part| match part {
            WrittenPart::Reused(part) => Some(*part),
            _ => None,
        })
    }
}
