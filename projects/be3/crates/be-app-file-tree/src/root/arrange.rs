//! How the files list a block's children: as a tree or as icons, in the block's own order or
//! sorted. Each container keeps its own arrangement in the view (projects/be3/decisions/
//! file_tree_arrangements_live_in_the_view.md), so any block with children gets one: a folder,
//! a workspace, a text block, a presentation.

use be_wasm_schema::Schema;
use std::cmp::Reverse;
use std::collections::HashMap;

use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_DOWN_A_Z, ICON_CALENDAR, ICON_GRID_2X2, ICON_GRID_3X3, ICON_HARD_DRIVE,
    ICON_LIST_ORDERED, ICON_LIST_TREE, ICON_SHAPES,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, Editor};
use uuid::Uuid;

/// How a container's children are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum Display {
    /// Rows, each block that holds others opening below its row.
    #[default]
    Tree,
    /// A grid of small tiles, each the block's icon and name.
    SmallIcons,
    /// A grid of cards, each the block's preview or icon, its name and its kind.
    LargeIcons,
}

impl Display {
    pub(crate) const ALL: [Self; 3] = [Self::Tree, Self::SmallIcons, Self::LargeIcons];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::SmallIcons => "Small icons",
            Self::LargeIcons => "Large icons",
        }
    }

    pub(crate) fn glyph(self) -> Glyph {
        match self {
            Self::Tree => ICON_LIST_TREE,
            Self::SmallIcons => ICON_GRID_3X3,
            Self::LargeIcons => ICON_GRID_2X2,
        }
    }

    pub(crate) fn named(self) -> &'static str {
        match self {
            Self::Tree => "tree",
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
    pub(crate) fn key(
        self,
        block: &BlockInfo,
        types: &dyn BlockTypes,
        size: impl FnOnce() -> u64,
    ) -> SortKey {
        let name = || block.label(types).name.to_lowercase();
        match self {
            Self::BlockOrder => SortKey::Kept,
            Self::Name => SortKey::Name(name()),
            Self::Kind => {
                let kind = types.display_name(block.block_type).map(str::to_lowercase);
                SortKey::Kind(kind.is_none(), kind, name())
            }
            Self::Created => SortKey::Newest(Reverse(block.id)),
            Self::Size => SortKey::Largest(Reverse(size()), name()),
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

/// How one container lists its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub(crate) struct Arrangement {
    pub(crate) display: Display,
    pub(crate) sort: Sort,
}

/// Each container's arrangement that is not the default, kept in the view so the files show
/// them as they were left.
#[derive(Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Arranged {
    containers: Vec<(Uuid, Arrangement)>,
}

impl ViewStateKind for Arranged {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_6172_7261_0001);
}

#[derive(Clone, Copy)]
pub(crate) struct Arrangements {
    by_container: Signal<HashMap<Uuid, Arrangement>>,
}

impl Arrangements {
    pub(crate) fn new(editor: Editor) -> Self {
        let by_container = create_signal(HashMap::<Uuid, Arrangement>::new());
        editor.view_state::<Arranged>().keep(
            move |kept| {
                by_container.set(
                    kept.map(|kept| kept.containers.into_iter().collect())
                        .unwrap_or_default(),
                );
            },
            move || {
                let mut containers: Vec<_> = by_container.get().into_iter().collect();
                containers.sort_unstable_by_key(|(id, _)| *id);
                Arranged { containers }
            },
        );
        Self { by_container }
    }

    /// Container `id`'s arrangement, as it changes.
    pub(crate) fn of(&self, id: Uuid) -> Arrangement {
        self.by_container
            .with(|all| all.get(&id).copied().unwrap_or_default())
    }

    pub(crate) fn show(&self, id: Uuid, display: Display) {
        self.change(id, |arrangement| arrangement.display = display);
    }

    pub(crate) fn sort(&self, id: Uuid, sort: Sort) {
        self.change(id, |arrangement| arrangement.sort = sort);
    }

    fn change(&self, id: Uuid, change: impl FnOnce(&mut Arrangement)) {
        let mut arrangement = untrack(|| self.of(id));
        change(&mut arrangement);
        if untrack(|| self.of(id)) == arrangement {
            return;
        }
        self.by_container.update(|all| {
            match arrangement == Arrangement::default() {
                true => all.remove(&id),
                false => all.insert(id, arrangement),
            };
        });
    }
}

/// The choices of container `id`'s arrangement, as menu items: how it shows its children, then
/// the order it lists them in. `on_display` hears a display chosen.
#[component]
pub(crate) fn ArrangeItems(
    arrangements: Arrangements,
    id: Memo<Option<Uuid>>,
    on_display: Callback<Display>,
) -> Children<MenuItem> {
    // The container is read as it is chosen, so a menu kept while the files zoom from one
    // block to another acts on the one zoomed into.
    let arranged = move || id.get().map(|id| arrangements.of(id)).unwrap_or_default();
    let displays = view! {
        <ForEach value={move || Display::ALL.to_vec()}>|display: Display|
            <MenuItem
                label={display.label()}
                glyph={display.glyph()}
                radio=true
                checked={move || Some(arranged().display == display)}
                @test_id={format!("file-tree.display.{}", display.named())}
                on_click={move || {
                    if let Some(id) = id.get_untracked() {
                        arrangements.show(id, display);
                        on_display.call(display);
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
                checked={move || Some(arranged().sort == sort)}
                @test_id={format!("file-tree.sort.{}", sort.named())}
                on_click={move || {
                    if let Some(id) = id.get_untracked() {
                        arrangements.sort(id, sort);
                    }
                }}
            />
        </ForEach>
    };
    Children::from([into_segment(displays), into_segment(sorts)])
}
