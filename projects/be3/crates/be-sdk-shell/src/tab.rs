use be_sdk_beui::be_sdk_ui::{BlockCatalog, EditorEntry};
use beui::dock::{DockOpensIn, TabId};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabItem {
    pub id: Uuid,
    pub block_type: Uuid,
    pub editor: Option<Uuid>,
    /// Whether it was opened as a page (`OpenRequest::page`): the block in that editor, another
    /// than the block's document (a folder in the files, the settings' storage).
    pub page: bool,
    /// Where it goes as it is opened: after the document a link in opened it, in its tab, or over
    /// the page that opened it.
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

    /// The editor a page of a block is named after, its name and its icon: one of the block's type
    /// that the block doesn't open in by itself. Any other page is named after its block.
    pub(crate) fn page_editor<'a>(&self, types: &'a BlockCatalog) -> Option<&'a EditorEntry> {
        let editor = self.editor.filter(|_| self.page)?;
        let another = types.edits(editor, self.block_type, None)
            && types.own_editor(self.block_type, None) != Some(editor);
        types.editor(editor).filter(|_| another)
    }

    pub fn after(mut self, tab: Option<TabId>) -> Self {
        self.opens_in = tab.map(DockOpensIn::After);
        self
    }

    pub fn over(mut self, tab: Option<TabId>) -> Self {
        self.opens_in = tab.map(DockOpensIn::Over);
        self
    }
}
