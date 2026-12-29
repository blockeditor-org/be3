use be_sdk_beui::be_sdk_ui::{BlockCatalog, EditorEntry};
use beui::dock::{DockOpensIn, TabId};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabItem {
    pub id: Uuid,
    pub block_type: Uuid,
    pub editor: Option<Uuid>,
    /// Whether it is a page of the block, which the block itself opened in another of its
    /// editors (the settings' storage): a document of its own beside the block's.
    pub page: bool,
    /// Where it goes as it is opened: after the document a link in opened it, in its tab.
    pub opens_in: Option<DockOpensIn<TabId>>,
}

impl TabItem {
    pub fn new(id: Uuid, block_type: Uuid) -> Self {
        Self {
            id,
            block_type,
            editor: None,
            page: false,
            opens_in: None,
        }
    }

    pub fn edited_with(mut self, editor: Option<Uuid>) -> Self {
        self.editor = editor;
        self
    }

    pub fn page(mut self, page: bool) -> Self {
        self.page = page;
        self
    }

    /// `SavedDocument::document`.
    pub(crate) fn document(&self) -> (Uuid, Option<Uuid>) {
        (self.id, self.editor.filter(|_| self.page))
    }

    /// The editor a page of a block is named after, its name and its icon.
    pub(crate) fn page_editor<'a>(&self, types: &'a BlockCatalog) -> Option<&'a EditorEntry> {
        types.editor(self.editor.filter(|_| self.page)?)
    }

    pub fn after(mut self, tab: Option<TabId>) -> Self {
        self.opens_in = tab.map(DockOpensIn::After);
        self
    }
}
