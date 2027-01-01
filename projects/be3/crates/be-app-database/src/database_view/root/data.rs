use std::collections::HashSet;
use std::ops::Deref;

use be_sdk_beui::be_block::{PrefixRegistry, PrefixRegistryContent, normal_prefix};
use be_sdk_beui::be_block_content::{BlockContent, ObjectId};
use be_sdk_beui::beui::dock::DockingLayout;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{
    BlockParent, BlockQuery, Editor, EditorExt, LiveExt, NewBlock, OpenRequest, SettingsExt,
};
use be_sdk_database_view::groups::GroupKey;
use be_sdk_database_view::table::{Line, TableView, watch_database_blocks};
use be_sdk_formula::{Going, close_ranges};
use be_type_database::database::{
    CellValue, Database, DatabaseContent, DatabaseRow, DatabaseValue,
};
use be_type_database::database_view::{DatabaseView, DatabaseViewContent, DatabaseViewKind};
use be_type_text::{TextBlock, TextContent};
use uuid::Uuid;

pub type Data = ViewData;

/// The tab of the table's fields.
pub const FIELDS: &str = "fields";
pub const ROW: &str = "row";

/// A view of a table, with what its editor has around it.
#[derive(Clone, Copy)]
pub struct ViewData {
    table: TableView,
    pub toggled: Signal<HashSet<GroupKey>>,
    pub views: Memo<Vec<(Uuid, String)>>,
    pub name: Memo<String>,
    pub scatter_x: Memo<Option<Uuid>>,
    pub scatter_y: Memo<Option<Uuid>>,
    pub calendar_start: Memo<Option<Uuid>>,
    pub calendar_end: Memo<Option<Uuid>>,
    pub sharing_prefix: Memo<Vec<Uuid>>,
    /// The tabs of its editor.
    pub layout: DockingLayout<&'static str>,
}

impl Deref for ViewData {
    type Target = TableView;

    fn deref(&self) -> &TableView {
        &self.table
    }
}

impl ViewData {
    /// The view of its own of the table `editor` is of.
    pub fn of_table(editor: Editor) -> Data {
        Self::new(TableView::of_table(editor))
    }

    /// The view that is the block `editor` is of.
    pub fn of_view(editor: Editor) -> Data {
        Self::new(TableView::of_view(editor))
    }

    fn new(table: TableView) -> Data {
        let editor = table.editor();
        Self {
            table,
            toggled: create_signal(HashSet::new()),
            views: watch_views(editor, table.database_id),
            name: watch_name(editor, table.database_id),
            scatter_x: table.named_column(DatabaseView::SCATTER_X),
            scatter_y: table.named_column(DatabaseView::SCATTER_Y),
            calendar_start: table.named_column(DatabaseView::CALENDAR_START),
            calendar_end: table.named_column(DatabaseView::CALENDAR_END),
            sharing_prefix: keep_registered(
                editor,
                table.database_id,
                table.prefix,
                table.table_read_only,
            ),
            layout: DockingLayout::new(),
        }
    }

    pub fn toggle_group(&self, key: GroupKey) {
        self.toggled.update(|toggled| {
            if !toggled.remove(&key) {
                toggled.insert(key);
            }
        });
    }

    /// Selects `row`, which shows what is in it in front of the table's fields. A spreadsheet only
    /// selects it.
    pub fn open_row(&self, row: ObjectId) {
        self.cells
            .select(Line::Row(row), self.title_field.get_untracked());
        if self.kind.get_untracked() != DatabaseViewKind::Spreadsheet {
            self.layout.open(&ROW);
        }
    }

    pub fn new_row(&self, mut values: Vec<(Uuid, CellValue)>) -> ObjectId {
        for (field, value) in self.defaults.get_untracked() {
            if values.iter().all(|(set, _)| *set != field) {
                values.push((field, value.into()));
            }
        }
        let row = self.add_row(values);
        self.open_row(row);
        row
    }

    pub fn new_view(&self) {
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let editor = self.editor();
        let container = editor
            .info(self.editor().block_id())
            .get()
            .and_then(|info| info.parent)
            .and_then(BlockParent::block);
        let mut view = DatabaseView::of(database);
        view.kind = DatabaseViewKind::List;
        view.group_by = self.column(self.group_by.get_untracked());
        let count = self.views.with_untracked(Vec::len);
        let created = editor.create_placed(
            NewBlock::of(
                &DatabaseViewContent::new(&view),
                container.map_or(BlockParent::Unfiled, BlockParent::Block),
            )
            .named(format!("View {}", count + 1)),
        );
        self.editor()
            .open(OpenRequest::of(created, DatabaseViewContent::CONTENT_TYPE));
    }

    pub fn open_view(&self, view: Uuid) {
        let shown = match self.database_id.get_untracked() == Some(view) {
            true => DatabaseContent::CONTENT_TYPE,
            false => DatabaseViewContent::CONTENT_TYPE,
        };
        if view != self.editor().block_id() {
            self.editor().open(OpenRequest::of(view, shown));
        }
    }

    /// Shows the table's fields beside it, to change them.
    pub fn open_fields(&self) {
        self.layout.open(&FIELDS);
    }

    pub fn open_page(&self, row: ObjectId) {
        let page = match self.page_of(row) {
            Some(page) => Some(page),
            None if !self.table_read_only.get_untracked() => {
                let title = self.title_field.get_untracked().and_then(|field| {
                    match untrack(|| self.row(row))?.value(field)? {
                        DatabaseValue::String(text) => Some(text.clone()),
                        _ => None,
                    }
                });
                self.create_page(row, title.unwrap_or_default())
            }
            None => None,
        };
        if let Some(page) = page {
            self.editor()
                .open(OpenRequest::of(page, TextContent::CONTENT_TYPE));
        }
    }

    pub fn set_prefix(&self, prefix: String) {
        self.table().operate(Database::set_prefix(prefix));
    }

    pub fn page_of(&self, row: ObjectId) -> Option<Uuid> {
        self.table()
            .read(|database| database.field(row, DatabaseRow::PAGE))?
            .map(|page| page.0)
    }

    pub fn create_page(&self, row: ObjectId, name: String) -> Option<Uuid> {
        let database = self.database_id.get_untracked()?;
        let page = self.editor().create_block(
            NewBlock::of(&TextBlock::new("").content(), BlockParent::Block(database)).named(name),
        );
        let mut edit = Database::set_page(row, Some(page));
        let held = self
            .table()
            .read(|database| database.read::<DatabaseRow>(row));
        if let Some(held) = held.flatten() {
            edit.0.extend(held.filled(row, self.made()).0);
        }
        self.table().operate(edit);
        Some(page)
    }

    pub fn remove_row(&self, row: ObjectId) {
        if let Some(page) = self.page_of(row) {
            self.editor().set_parent(page, BlockParent::Detached);
        }
        if untrack(|| self.selected_row()) == Some(row) {
            self.cells.deselect();
        }
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let removed = self.fields.with_untracked(|fields| {
            self.table().read(|content| {
                let is_going = |going: Going| going == Going::Row(row.as_uuid());
                let mut edit = close_ranges(content, is_going);
                let removed = Database::remove_row_and_links(content, database, fields, row);
                edit.0.extend(removed.0);
                edit
            })
        });
        if let Some(edit) = removed {
            self.table().operate(edit);
        }
    }
}

/// The table, which shows its own view, then the views of it that are blocks.
fn watch_views(editor: Editor, database_id: Memo<Option<Uuid>>) -> Memo<Vec<(Uuid, String)>> {
    let own = editor.block_id();
    let blocks = watch_database_blocks(editor, database_id, BlockQuery::Backrefs, |backrefs| {
        let views = backrefs.into_iter();
        let views = views.filter(|info| info.block_type == DatabaseViewContent::CONTENT_TYPE);
        let named = views.map(|info| (info.id, info.name().unwrap_or_default()));
        named.collect::<Vec<(Uuid, String)>>()
    });
    create_memo(move || {
        let table = database_id.get();
        let mut views: Vec<(Uuid, String)> = Vec::new();
        views.extend(table.map(|table| (table, "All".to_owned())));
        views.extend(blocks.get());
        if views.iter().all(|(id, _)| *id != own) {
            views.push((own, String::new()));
        }
        for (index, (_, name)) in views.iter_mut().enumerate() {
            if name.trim().is_empty() {
                *name = format!("View {}", index + 1);
            }
        }
        views
    })
}

fn watch_name(editor: Editor, database_id: Memo<Option<Uuid>>) -> Memo<String> {
    watch_database_blocks(editor, database_id, BlockQuery::Block, |block| {
        block
            .into_iter()
            .next()
            .and_then(|info| info.name())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Database".to_owned())
    })
}

fn keep_registered(
    editor: Editor,
    database_id: Memo<Option<Uuid>>,
    prefix: Memo<String>,
    read_only: Memo<bool>,
) -> Memo<Vec<Uuid>> {
    let nearest = editor.nearest_settings(editor.block_id(), PrefixRegistryContent::CONTENT_TYPE);
    let registry = create_memo(move || nearest.get().map(|set| set.block));
    create_effect(move || {
        let (Some(database), true) = (database_id.get(), !read_only.get()) else {
            return;
        };
        let wanted = normal_prefix(&prefix.get());
        match registry.get() {
            Some(registry) => {
                let held = editor.content_signal::<PrefixRegistryContent>(registry);
                let Ok(registered) =
                    held.read(|content| content.root().prefix_of(database).map(normal_prefix))
                else {
                    return;
                };
                let owner = untrack(|| nearest.get().map(|set| set.owner));
                if registered.unwrap_or_default() != wanted
                    && owner.is_some_and(|owner| editor.can_edit(owner).get())
                {
                    untrack(|| held.operate(PrefixRegistry::register(database, Some(&wanted))));
                }
            }
            None if !wanted.is_empty() => untrack(|| {
                let Some(owner) = editor.workspace_of(editor.block_id()) else {
                    return;
                };
                let mut content = PrefixRegistryContent::default();
                content.apply(&PrefixRegistry::register(database, Some(&wanted)));
                editor.ensure_block_kind::<PrefixRegistry>(owner, content);
            }),
            None => {}
        }
    });
    create_memo(move || {
        let Some(registry) = registry.get() else {
            return Vec::new();
        };
        let wanted = prefix.get();
        let own = database_id.get();
        editor
            .content_signal::<PrefixRegistryContent>(registry)
            .read(|content| {
                content
                    .root()
                    .databases_with(&wanted)
                    .into_iter()
                    .filter(|database| Some(*database) != own)
                    .collect()
            })
            .unwrap_or_default()
    })
}
