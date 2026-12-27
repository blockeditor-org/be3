use beui::dock::TabId;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabItem {
    pub id: Uuid,
    pub block_type: Uuid,
    pub editor: Option<Uuid>,
    /// The tab of the document a link in opened it, whose tab it is added to.
    pub opened_in: Option<TabId>,
}

impl TabItem {
    pub fn new(id: Uuid, block_type: Uuid) -> Self {
        Self {
            id,
            block_type,
            editor: None,
            opened_in: None,
        }
    }

    pub fn edited_with(mut self, editor: Option<Uuid>) -> Self {
        self.editor = editor;
        self
    }

    pub fn opened_in(mut self, tab: Option<TabId>) -> Self {
        self.opened_in = tab;
        self
    }
}
