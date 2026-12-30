//! How the files list a block's children: as a tree, of either size, or as icons, in the block's own order or
//! sorted. Each container keeps its own arrangement in the view (projects/be3/decisions/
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
use be_sdk_beui::{BlockInfo, Editor};
use uuid::Uuid;

use super::kept::KeptByContainer;

/// How a container's children are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum Display {
    /// Rows of one line, each block that holds others opening below its row.
    CompactTree,
    /// The same with room for a finger, and for what each block is below its name.
    ComfortableTree,
    /// A grid of small tiles, each the block's icon and name.
    SmallIcons,
    /// A grid of cards, each the block's preview or icon, its name and its kind.
    LargeIcons,
}

impl Display {
    /// Those of the page above every workspace, whose rows are of many containers.
    pub(crate) const TREES: [Self; 2] = [Self::CompactTree, Self::ComfortableTree];
    pub(crate) const ALL: [Self; 4] = [
        Self::CompactTree,
        Self::ComfortableTree,
        Self::SmallIcons,
        Self::LargeIcons,
    ];

    /// How large the tiles are, where it is not a tree.
    pub(crate) fn tiles(self) -> Option<TileSize> {
        match self {
            Self::CompactTree | Self::ComfortableTree => None,
            Self::SmallIcons => Some(TileSize::Small),
            Self::LargeIcons => Some(TileSize::Large),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::CompactTree => "Compact tree",
            Self::ComfortableTree => "Comfortable tree",
            Self::SmallIcons => "Small icons",
            Self::LargeIcons => "Large icons",
        }
    }

    pub(crate) fn glyph(self) -> Glyph {
        match self {
            Self::CompactTree => ICON_ROWS_4,
            Self::ComfortableTree => ICON_ROWS_2,
            Self::SmallIcons => ICON_GRID_3X3,
            Self::LargeIcons => ICON_GRID_2X2,
        }
    }

    pub(crate) fn named(self) -> &'static str {
        match self {
            Self::CompactTree => "compact-tree",
            Self::ComfortableTree => "comfortable-tree",
            Self::SmallIcons => "small-icons",
            Self::LargeIcons => "large-icons",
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
            Self::BlockOrder => "Block order",
            Self::Name => "Name",
            Self::Kind => "Kind",
            Self::Created => "Newest first",
            Self::Size => "Largest first",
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
/// as it was left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub(crate) struct Arrangement {
    /// By the main pointer until one is chosen.
    pub(crate) display: Option<Display>,
    pub(crate) sort: Sort,
}

impl ViewStateKind for Arrangement {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_6172_7261_0001);
}

#[derive(Clone, Copy)]
pub(crate) struct Arrangements {
    kept: KeptByContainer<Arrangement>,
    pointed: Memo<TreeSize>,
}

impl Arrangements {
    pub(crate) fn new(editor: Editor) -> Self {
        Self {
            kept: KeptByContainer::new(editor),
            pointed: use_tree_size(),
        }
    }

    fn of(&self, id: Uuid) -> Arrangement {
        self.kept.of(id).unwrap_or_default()
    }

    /// How container `id`'s children are shown on its page, as it changes.
    pub(crate) fn display(&self, id: Uuid) -> Display {
        let chosen = self.of(id).display;
        chosen.unwrap_or_else(|| match self.pointed.get() {
            TreeSize::Compact => Display::CompactTree,
            TreeSize::Comfortable => Display::ComfortableTree,
        })
    }

    /// The order container `id`'s children are listed in, as it changes.
    pub(crate) fn sort(&self, id: Uuid) -> Sort {
        self.of(id).sort
    }

    pub(crate) fn show_as(&self, id: Uuid, display: Display) {
        self.change(id, |arrangement| arrangement.display = Some(display));
    }

    pub(crate) fn sort_by(&self, id: Uuid, sort: Sort) {
        self.change(id, |arrangement| arrangement.sort = sort);
    }

    fn change(&self, id: Uuid, change: impl FnOnce(&mut Arrangement)) {
        let mut arrangement = untrack(|| self.of(id));
        change(&mut arrangement);
        self.kept.set(id, arrangement);
    }
}

/// The choices of container `id`'s arrangement, as menu items: how it shows its children, then
/// the order it lists them in. `on_display` hears a display chosen.
#[component]
pub(crate) fn ArrangeItems(
    arrangements: Arrangements,
    id: Memo<Option<Uuid>>,
    on_display: Callback<()>,
) -> Children<MenuItem> {
    let displays = view! {
        <ForEach value={move || Display::ALL.to_vec()}>|display: Display|
            <MenuItem
                label={display.label()}
                glyph={display.glyph()}
                radio=true
                checked={move || Some(id.get().map(|id| arrangements.display(id)) == Some(display))}
                @test_id={format!("file-tree.display.{}", display.named())}
                on_click={move || {
                    if let Some(id) = id.get_untracked() {
                        arrangements.show_as(id, display);
                        on_display.call(());
                    }
                }}
            />
        </ForEach>
    };
    let sorts = view! {
        <ForEach value={move || Sort::ALL.to_vec()}>|sort: Sort|
            <MenuItem
                label={sort.label()}
                glyph={sort.glyph()}
                radio=true
                separated={sort == Sort::BlockOrder}
                checked={move || Some(id.get().map(|id| arrangements.sort(id)) == Some(sort))}
                @test_id={format!("file-tree.sort.{}", sort.named())}
                on_click={move || {
                    if let Some(id) = id.get_untracked() {
                        arrangements.sort_by(id, sort);
                    }
                }}
            />
        </ForEach>
    };
    Children::from([into_segment(displays), into_segment(sorts)])
}
