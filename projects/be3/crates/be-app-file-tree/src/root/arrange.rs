//! How the files list a block's children: as rows or as cards, each in two sizes, in the block's own
//! order or sorted. Each container keeps its own arrangement in the view (projects/be3/decisions/
//! file_tree_arrangements_live_in_the_view.md), so any block with children gets one: a folder,
//! a workspace, a text block, a presentation.

use be_wasm_schema::Schema;
use std::cmp::Reverse;

use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_DOWN_A_Z, ICON_CALENDAR, ICON_GRID_2X2, ICON_GRID_3X3, ICON_HARD_DRIVE,
    ICON_LIST_ORDERED, ICON_ROWS_2, ICON_ROWS_4, ICON_SHAPES,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::sections::files_section;
use be_sdk_beui::{BlockInfo, Editor};
use uuid::Uuid;

use super::kept::KeptByContainer;

/// How large what a container lists is shown, the smaller first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum Extent {
    Small,
    Large,
}

/// One of the sizes a list has, or a grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Scale {
    pub(crate) grid: bool,
    pub(crate) extent: Extent,
}

impl Scale {
    pub(crate) fn all(grid: bool) -> [Self; 2] {
        [Extent::Small, Extent::Large].map(|extent| Self { grid, extent })
    }

    pub(crate) fn label(self) -> &'static str {
        match (self.grid, self.extent) {
            (false, Extent::Small) => "Compact",
            (false, Extent::Large) => "Comfortable",
            (true, Extent::Small) => "Small pictures",
            (true, Extent::Large) => "Large pictures",
        }
    }

    pub(crate) fn glyph(self) -> Glyph {
        match (self.grid, self.extent) {
            (false, Extent::Small) => ICON_ROWS_4,
            (false, Extent::Large) => ICON_ROWS_2,
            (true, Extent::Small) => ICON_GRID_3X3,
            (true, Extent::Large) => ICON_GRID_2X2,
        }
    }

    pub(crate) fn named(self) -> &'static str {
        match (self.grid, self.extent) {
            (false, Extent::Small) => "compact",
            (false, Extent::Large) => "comfortable",
            (true, Extent::Small) => "small",
            (true, Extent::Large) => "large",
        }
    }
}

/// The order a container's children are listed in. Only `BlockOrder` is the block's own,
/// which dragging changes; the others are a sorted view that leaves the block as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum Sort {
    #[default]
    BlockOrder,
    /// A to Z.
    Name,
    /// By the kind's name, then by name.
    Kind,
    /// Newest first: block ids are UUIDv7, so they order by when the block was made.
    Created,
    /// Largest first, counting what each holds.
    Size,
}

impl Sort {
    pub(crate) const ALL: [Self; 5] = [
        Self::BlockOrder,
        Self::Name,
        Self::Kind,
        Self::Created,
        Self::Size,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::BlockOrder => "My order",
            Self::Name => "Name",
            Self::Kind => "Kind",
            Self::Created => "Newest first",
            Self::Size => "Largest first",
        }
    }

    /// As it is said of a folder in this order.
    pub(crate) fn said(self) -> &'static str {
        match self {
            Self::BlockOrder => "in its own order",
            Self::Name => "by name",
            Self::Kind => "by kind",
            Self::Created => "newest first",
            Self::Size => "largest first",
        }
    }

    pub(crate) fn glyph(self) -> Glyph {
        match self {
            Self::BlockOrder => ICON_LIST_ORDERED,
            Self::Name => ICON_ARROW_DOWN_A_Z,
            Self::Kind => ICON_SHAPES,
            Self::Created => ICON_CALENDAR,
            Self::Size => ICON_HARD_DRIVE,
        }
    }

    pub(crate) fn named(self) -> &'static str {
        match self {
            Self::BlockOrder => "block-order",
            Self::Name => "name",
            Self::Kind => "kind",
            Self::Created => "created",
            Self::Size => "size",
        }
    }

    /// What a child of a container listed in this order is placed by among the others. Those
    /// that tie keep the container's order. `size` says what the child and all below it take.
    pub(crate) fn key(self, block: &BlockInfo, types: &dyn BlockTypes, size: u64) -> SortKey {
        let name = || block.label(types).name.to_lowercase();
        match self {
            Self::BlockOrder => SortKey::Kept,
            Self::Name => SortKey::Name(name()),
            Self::Kind => {
                let kind = types.display_name(block.block_type).map(str::to_lowercase);
                SortKey::Kind(kind.is_none(), kind, name())
            }
            Self::Created => SortKey::Newest(Reverse(block.id)),
            Self::Size => SortKey::Largest(Reverse(size), name()),
        }
    }
}

/// Where a child goes in its container's `Sort`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SortKey {
    Kept,
    Name(String),
    /// A kind with no name sorts after every named one.
    Kind(bool, Option<String>, String),
    Newest(Reverse<Uuid>),
    Largest(Reverse<u64>, String),
}

/// How one container lists its children, kept in the view once it is chosen, so the files show it
/// as it was left. Each way of showing them keeps its own size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub(crate) struct Arrangement {
    grid: bool,
    /// By the main pointer until one is chosen.
    rows: Option<Extent>,
    pictures: Option<Extent>,
    /// As it lists them itself (`Arrangements::unsorted`) until one is chosen.
    sort: Option<Sort>,
}

impl ViewStateKind for Arrangement {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_6172_7261_0001);
}

#[derive(Clone, Copy)]
pub(crate) struct Arrangements {
    editor: Editor,
    kept: KeptByContainer<Arrangement>,
    pointed: Memo<TreeSize>,
}

impl Arrangements {
    pub(crate) fn new(editor: Editor) -> Self {
        Self {
            editor,
            kept: KeptByContainer::new(editor),
            pointed: use_tree_size(),
        }
    }

    fn of(&self, id: Uuid) -> Arrangement {
        self.kept.of(id).unwrap_or_default()
    }

    /// Whether container `id`'s children are shown as cards, as it changes.
    pub(crate) fn grid(&self, id: Uuid) -> bool {
        self.of(id).grid
    }

    /// How large they are as rows, or as cards, as it changes.
    pub(crate) fn extent(&self, id: Uuid, grid: bool) -> Extent {
        let arrangement = self.of(id);
        let pointed = || match self.pointed.get() {
            TreeSize::Compact => Extent::Small,
            TreeSize::Comfortable | TreeSize::Pictured => Extent::Large,
        };
        match grid {
            true => arrangement.pictures.unwrap_or(Extent::Large),
            false => arrangement.rows.unwrap_or_else(pointed),
        }
    }

    /// The order container `id` lists its children in by itself: its block's, and in a section of the
    /// files, which has none, newest first.
    pub(crate) fn unsorted(&self, id: Uuid) -> Sort {
        match files_section(self.editor, id) {
            Some(_) => Sort::Created,
            None => Sort::BlockOrder,
        }
    }

    /// The order container `id`'s children are sorted in, where that is not its own.
    pub(crate) fn sorted(&self, id: Uuid) -> Option<Sort> {
        Some(self.sort(id)).filter(|sort| *sort != self.unsorted(id))
    }

    /// The order container `id`'s children are listed in, as it changes.
    pub(crate) fn sort(&self, id: Uuid) -> Sort {
        self.of(id).sort.unwrap_or_else(|| self.unsorted(id))
    }

    pub(crate) fn show_as(&self, id: Uuid, grid: bool) {
        self.change(id, |arrangement| arrangement.grid = grid);
    }

    pub(crate) fn scale(&self, id: Uuid, scale: Scale) {
        self.change(id, |arrangement| {
            let extent = match scale.grid {
                true => &mut arrangement.pictures,
                false => &mut arrangement.rows,
            };
            *extent = Some(scale.extent);
        });
    }

    pub(crate) fn sort_by(&self, id: Uuid, sort: Sort) {
        self.change(id, |arrangement| arrangement.sort = Some(sort));
    }

    fn change(&self, id: Uuid, change: impl FnOnce(&mut Arrangement)) {
        let mut arrangement = untrack(|| self.of(id));
        change(&mut arrangement);
        self.kept.set(id, arrangement);
    }
}
