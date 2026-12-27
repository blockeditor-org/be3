use std::collections::HashSet;

use be_block_model::{Anchor, BlockRef, Change, Document, Edit, List, Model, ObjectId};
use uuid::Uuid;

use be_block_content::{ChildChange, Root};

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Presentation {
    pub slides: List<Slide>,
}

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Slide {
    pub block: Option<BlockRef>,
    pub notes: Option<BlockRef>,
}

impl Presentation {
    fn anchor_at(&self, index: usize, skipping: Option<ObjectId>) -> Anchor {
        let others: Vec<ObjectId> = self
            .slides
            .iter()
            .map(|slide| slide.id)
            .filter(|id| Some(*id) != skipping)
            .collect();
        if index >= others.len() {
            return Anchor::End;
        }
        index
            .checked_sub(1)
            .map_or(Anchor::Start, |previous| Anchor::After(others[previous]))
    }

    pub fn insert(&self, slide: ObjectId, index: usize, block: Uuid) -> Edit {
        Self::SLIDES
            .insert_as(
                slide,
                ObjectId::ROOT,
                self.anchor_at(index, None),
                &Slide {
                    block: Some(BlockRef(block)),
                    notes: None,
                },
            )
            .into()
    }

    pub fn remove(slide: ObjectId) -> Edit {
        Change::remove(slide).into()
    }

    pub fn move_to(&self, slide: ObjectId, index: usize) -> Edit {
        Self::SLIDES
            .move_into(ObjectId::ROOT, self.anchor_at(index, Some(slide)), slide)
            .into()
    }

    pub fn set_block(slide: ObjectId, block: Uuid) -> Edit {
        Slide::BLOCK.set(slide, &Some(BlockRef(block))).into()
    }

    pub fn set_notes(slide: ObjectId, notes: Option<Uuid>) -> Edit {
        Slide::NOTES.set(slide, &notes.map(BlockRef)).into()
    }
}

impl Root for Presentation {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x7072_6573_656e_7461_7469_6f6e_0001);

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        let mut seen = HashSet::new();
        held.slides
            .iter()
            .flat_map(|slide| [slide.block, slide.notes])
            .flatten()
            .map(|BlockRef(block)| block)
            .filter(|block| seen.insert(*block))
            .collect()
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        let showing = |block: Uuid| {
            held.slides
                .iter()
                .filter(move |slide| slide.block == Some(BlockRef(block)))
        };
        let noting = |block: Uuid| {
            held.slides
                .iter()
                .filter(move |slide| slide.notes == Some(BlockRef(block)))
        };
        Some(match change {
            ChildChange::Reorder { .. } => return None,
            ChildChange::Add(block) => held.insert(ObjectId::new(), held.slides.len(), block),
            ChildChange::Delete(block) => showing(block)
                .map(|slide| Change::remove(slide.id))
                .chain(
                    noting(block)
                        .filter(|slide| slide.block != Some(BlockRef(block)))
                        .flat_map(|slide| Self::set_notes(slide.id, None).0),
                )
                .collect(),
            ChildChange::Replace { old, new } => showing(old)
                .flat_map(|slide| Self::set_block(slide.id, new).0)
                .chain(noting(old).flat_map(|slide| Self::set_notes(slide.id, Some(new)).0))
                .collect(),
        })
    }
}

pub type PresentationContent = Document<Presentation>;
