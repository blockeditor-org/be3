use be_block_content::{ViewRef, ViewStateKind};
use be_lib_stable_hash::HashSet;
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::SavedDockLayout;

/// The tabs a shell showed last, kept in its session's view state: the open ones, then the closed,
/// each from the one shown last. A view is in one of them at most.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Recent(pub Vec<RecentTab>);

impl ViewStateKind for Recent {
    const ID: Uuid = Uuid::from_u128(0x7368_656c_6c2d_7265_6365_6e74_0000_0001);
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RecentTab {
    /// The one shown last first.
    pub documents: Vec<SavedDocument>,
    /// How they lie in the tab, by their numbers. It may hold others, which were taken out since.
    pub layout: SavedDockLayout,
}

/// A document of a shell's tab, under its number in the shell's layout.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SavedDocument {
    pub tab: u64,
    pub view: ViewRef,
    pub block: Uuid,
    pub block_type: Uuid,
    /// The editor asked for, if one was.
    pub editor: Option<Uuid>,
    /// The editor `view` is of.
    pub drawn_by: Uuid,
    pub page: bool,
}

pub const MAX_RECENT: usize = 50;

impl Recent {
    /// This with `open` as the tabs open now, whose views are `views`: a tab closed since stays as
    /// it was, and a document opened again leaves the closed tab it was in. The second is what
    /// `MAX_RECENT` leaves no room for.
    pub fn with_open(self, open: Vec<RecentTab>, views: &HashSet<Uuid>) -> (Self, Vec<RecentTab>) {
        let mut tabs = open;
        for mut tab in self.0 {
            let mut documents = std::mem::take(&mut tab.documents);
            documents.retain(|held| held.view.block().is_some_and(|view| !views.contains(&view)));
            if !documents.is_empty() {
                tabs.push(RecentTab { documents, ..tab });
            }
        }
        let past = tabs.split_off(tabs.len().min(MAX_RECENT));
        (Self(tabs), past)
    }

    /// The documents of each tab, to list: each block once, where it was shown last.
    pub fn listed(&self) -> Vec<Vec<SavedDocument>> {
        let mut seen = HashSet::default();
        let tabs = self.0.iter().map(|tab| {
            let documents = tab.documents.iter().copied();
            documents
                .filter(|held| held.view.block().is_some())
                .filter(|held| seen.insert((held.block, held.page.then_some(held.drawn_by))))
                .collect::<Vec<_>>()
        });
        tabs.filter(|documents| !documents.is_empty()).collect()
    }
}
