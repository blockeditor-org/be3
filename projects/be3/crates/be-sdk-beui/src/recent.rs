use be_block_content::{ViewRef, ViewStateKind};
use be_lib_stable_hash::HashSet;
use be_wasm_schema::Schema;
use uuid::Uuid;

use beui::reactive::*;

use crate::{BlockQuery, Editor, LiveExt, SavedDockLayout};

/// The tabs a shell showed last, kept in its session's view state, each from the one shown last. A
/// view is in one of them at most.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Recent {
    pub open: Vec<RecentTab>,
    pub closed: Vec<RecentTab>,
}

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

const MAX_RECENT: usize = 50;

impl SavedDocument {
    /// What makes it the same document as another, whichever view shows it: the block, and of a
    /// page of the block its editor too.
    pub fn document(&self) -> (Uuid, Option<Uuid>) {
        (self.block, self.editor.filter(|_| self.page))
    }
}

impl Recent {
    /// This with `open` as the tabs open now, where `wrote` were: a tab closed since stays as it
    /// was, also where another device wrote over it, and a document opened again leaves the closed
    /// tab it was in. The second is what `MAX_RECENT` leaves no room for.
    pub fn with_open(self, open: Vec<RecentTab>, wrote: Vec<RecentTab>) -> (Self, Vec<RecentTab>) {
        let documents = open.iter().flat_map(|tab| &tab.documents);
        let mut views: HashSet<Uuid> = documents.filter_map(|held| held.view.block()).collect();
        let mut closed = Vec::new();
        for mut tab in wrote.into_iter().chain(self.open).chain(self.closed) {
            let mut documents = std::mem::take(&mut tab.documents);
            documents.retain(|held| held.view.block().is_some_and(|view| views.insert(view)));
            if !documents.is_empty() {
                closed.push(RecentTab { documents, ..tab });
            }
        }
        let room = MAX_RECENT.saturating_sub(open.len());
        let past = closed.split_off(closed.len().min(room));
        (Self { open, closed }, past)
    }

    /// The documents of each tab, the open ones first, without those of `open`
    /// (`SavedDocument::document`): each once, where it was shown last.
    pub fn listed_beside(
        &self,
        open: impl IntoIterator<Item = (Uuid, Option<Uuid>)>,
    ) -> Vec<Vec<SavedDocument>> {
        let mut seen = HashSet::from_iter(open);
        let tabs = self.tabs().map(|tab| {
            let documents = tab.documents.iter().copied();
            documents
                .filter(|held| held.view.block().is_some())
                .filter(|held| seen.insert(held.document()))
                .collect::<Vec<_>>()
        });
        tabs.filter(|documents| !documents.is_empty()).collect()
    }

    pub fn tabs(&self) -> impl Iterator<Item = &RecentTab> {
        self.open.iter().chain(&self.closed)
    }
}

/// Whether each block is known and not deleted.
pub fn blocks_there(editor: Editor) -> KeyedItems<Uuid, Memo<bool>> {
    KeyedItems::new(move |id| {
        let found = editor.blocks().blocks(BlockQuery::Block(id));
        create_memo(move || {
            let found = found.get();
            found.is_ok_and(|found| found.iter().any(|info| !info.deleted))
        })
    })
}

/// The documents of the tabs `listed` gives, without those that are gone, nor a tab left with none.
pub fn documents_there(
    editor: Editor,
    listed: impl Fn() -> Option<Vec<Vec<SavedDocument>>> + 'static,
) -> Memo<Option<Vec<Vec<SavedDocument>>>> {
    let there = blocks_there(editor);
    create_memo(move || {
        let mut tabs = listed()?;
        let blocks: HashSet<Uuid> = tabs.iter().flatten().map(|held| held.block).collect();
        let blocks: Vec<Uuid> = blocks.into_iter().collect();
        let shown = there.map(blocks.clone());
        let shown = blocks.into_iter().zip(shown.items());
        let shown: HashSet<Uuid> = shown
            .filter(|(_, there)| there.get())
            .map(|(id, _)| id)
            .collect();
        for documents in &mut tabs {
            documents.retain(|held| shown.contains(&held.block));
        }
        tabs.retain(|documents| !documents.is_empty());
        Some(tabs)
    })
}
