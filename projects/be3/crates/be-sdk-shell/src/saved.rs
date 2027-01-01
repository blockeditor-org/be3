use be_wasm_schema::Schema;
use std::collections::HashMap;

use be_sdk_beui::be_block_content::{EditorView, ViewStateKind};
use be_sdk_beui::beui::dock::{DockingSnapshot, TabId};
use be_sdk_beui::{SavedDockLayout, SavedDocument};
use uuid::Uuid;

use super::program::ProgramRecord;
use super::tab::TabItem;

/// The session's dock, its tabs with their view blocks, and its programs.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SavedLayout {
    dock: SavedDockLayout,
    next_tab: u64,
    tabs: Vec<SavedDocument>,
    programs: Vec<SavedProgram>,
}

impl ViewStateKind for SavedLayout {
    const ID: Uuid = Uuid::from_u128(0x7368_656c_6c2d_6c61_796f_7574_0000_0001);
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SavedProgram {
    pub tab: u64,
    pub record: ProgramRecord,
}

pub(crate) struct Restored {
    pub(crate) dock: DockingSnapshot<TabId>,
    pub(crate) next_tab: u64,
    pub(crate) tabs: HashMap<TabId, (TabItem, Uuid)>,
    pub(crate) programs: Vec<(TabId, ProgramRecord)>,
}

pub(crate) fn save(
    dock: &DockingSnapshot<TabId>,
    next_tab: u64,
    mut tabs: Vec<SavedDocument>,
    programs: Vec<(TabId, ProgramRecord)>,
) -> SavedLayout {
    tabs.sort_by_key(|held| held.tab);
    SavedLayout {
        dock: SavedDockLayout::of(dock),
        next_tab,
        tabs,
        programs: programs
            .into_iter()
            .map(|(tab, record)| SavedProgram {
                tab: tab.value(),
                record,
            })
            .collect(),
    }
}

/// The programs a session's view keeps in its layout.
pub fn saved_programs(view: &EditorView) -> Vec<SavedProgram> {
    view.view_state::<SavedLayout>(None)
        .and_then(Result::ok)
        .map(|saved| saved.programs)
        .unwrap_or_default()
}

pub(crate) fn item(held: &SavedDocument) -> TabItem {
    TabItem::new(held.block, held.block_type)
        .edited_with(held.editor)
        .page(held.page)
}

/// The layout as the session shows it; a tab whose view was deleted since is left out.
pub(crate) fn restore(saved: SavedLayout) -> Restored {
    let tabs = saved
        .tabs
        .iter()
        .filter_map(|held| Some((TabId::new(held.tab), (item(held), held.view.block()?))))
        .collect();
    Restored {
        dock: saved.dock.snapshot(),
        next_tab: saved.next_tab,
        tabs,
        programs: saved
            .programs
            .into_iter()
            .map(|saved| (TabId::new(saved.tab), saved.record))
            .collect(),
    }
}

/// The tabs' titles, shown for a reopened tab before its block is known.
#[derive(Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct SavedTitles(Vec<(u64, String)>);

impl ViewStateKind for SavedTitles {
    const ID: Uuid = Uuid::from_u128(0x7368_656c_6c2d_7469_746c_6573_0000_0001);
}

impl SavedTitles {
    pub(crate) fn of(titles: impl IntoIterator<Item = (TabId, String)>) -> Self {
        let mut saved: Vec<(u64, String)> = titles
            .into_iter()
            .map(|(tab, title)| (tab.value(), title))
            .collect();
        saved.sort();
        Self(saved)
    }

    pub(crate) fn titles(self) -> HashMap<TabId, String> {
        self.0
            .into_iter()
            .map(|(tab, title)| (TabId::new(tab), title))
            .collect()
    }
}
