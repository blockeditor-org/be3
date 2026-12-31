use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use be_sdk_beui::BlockInfo;
use be_sdk_beui::BlockParent;
use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block::{PrefixRegistry, PrefixRegistryContent, normal_prefix};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::be_block_content::be_block_model::{FieldRef, List, Model, ReadWhole};
use be_sdk_beui::be_block_content::{Misread, ObjectId, Touched};
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::dock::DockingLayout;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{
    BlockFilter, ContentProjection, Editor, EditorExt, LiveExt, NewBlock, Objects, OpenRequest,
    RelatedContent, SettingsExt,
};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_database::{
    relation_targets, watch_fields, watch_inverses, watch_row_labels, watch_title,
};
use be_type_database::database::Inverse;
use be_type_database::database::{
    CellValue, Database, DatabaseContent, DatabaseRow, DatabaseValue, Made, RowRef, cells_of,
    stored,
};
use be_type_database::database_schema::{DatabaseField, defaults};
use be_type_database::database_view::{
    ColumnRef, DatabaseView, DatabaseViewContent, DatabaseViewKind, SortDirection, ViewFilter,
};
use uuid::Uuid;

use crate::database_view::groups::{Arrangement, Group, GroupKey, Place, groupable};
use crate::database_view::sort::{BlockLabels, column_width};
use be_type_text::{TextBlock, TextContent};

pub type Data = ViewData;

/// The tab of the table's fields.
pub const FIELDS: &str = "fields";
pub const ROW: &str = "row";

/// A line of the table: a row, or one of the blank lines past the last, counted from 0, where
/// typing makes a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Row(ObjectId),
    New(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub line: Line,
    pub field: Option<Uuid>,
}

/// What a row's place in the view is worked out from. It reads the labels and the inverses only
/// where the arrangement does, so a change to them leaves the order of any other view alone.
#[derive(Clone, Copy)]
struct Placing {
    arrangement: Memo<Arrangement>,
    inverses: Memo<Vec<Inverse>>,
    labels: Reader<BlockLabels>,
}

impl Placing {
    fn place(&self, id: ObjectId, row: &Rc<DatabaseRow>) -> Place {
        self.arrangement.with(|arrangement| {
            let row = match arrangement.reads_inverses {
                true => shown_row(Rc::clone(row), id, self.inverses),
                false => Rc::clone(row),
            };
            self.with_labels(arrangement, |labels| arrangement.place(id, &row, labels))
        })
    }

    fn with_labels<T>(&self, by: &Arrangement, read: impl FnOnce(&BlockLabels) -> T) -> T {
        match by.reads_labels() {
            true => self.labels.with(read),
            false => read(&BlockLabels::default()),
        }
    }
}

/// Where the view shown is kept: the table's own in the table, any other in a block of its own.
#[derive(Clone, Copy)]
enum Kept {
    Table(ContentProjection<DatabaseContent>),
    Block(ContentProjection<DatabaseViewContent>),
}

impl Kept {
    fn id(self) -> ObjectId {
        match self {
            Self::Table(_) => Database::VIEW_ID,
            Self::Block(_) => ObjectId::ROOT,
        }
    }

    fn field<F>(self, field: FieldRef<DatabaseView, F>) -> Memo<F>
    where
        F: ReadWhole + Clone + PartialEq + 'static,
    {
        match self {
            Self::Table(table) => table.field(self.id(), field),
            Self::Block(view) => view.field(self.id(), field),
        }
    }

    /// Whether a newer version holds something in the view that this one does not read, so that it
    /// takes no change (`Document::is_locked`).
    fn locked(self) -> Memo<bool> {
        let id = self.id();
        let touched = Touched::Subtree(id);
        match self {
            Self::Table(table) => table.project_on(touched, move |table| table.is_locked(id)),
            Self::Block(view) => view.project_on(touched, move |view| view.is_locked(id)),
        }
    }

    fn column(self, field: FieldRef<DatabaseView, Option<ColumnRef>>) -> Memo<Option<Uuid>> {
        let column = self.field(field);
        create_memo(move || column.get().map(ColumnRef::id))
    }

    fn objects<T: Model + 'static>(
        self,
        field: FieldRef<DatabaseView, List<T>>,
    ) -> Memo<Objects<T>> {
        match self {
            Self::Table(table) => table.objects(self.id(), field),
            Self::Block(view) => view.objects(self.id(), field),
        }
    }

    fn operate(self, edit: Edit) {
        match self {
            Self::Table(table) => table.operate(edit),
            Self::Block(view) => view.operate(edit),
        }
    }

    fn edit(self, edit: impl FnOnce(&DatabaseView) -> Edit) {
        let view = match self {
            Self::Table(table) => table.read(|table| table.read::<DatabaseView>(self.id())),
            Self::Block(view) => view.read(|view| view.read::<DatabaseView>(self.id())),
        };
        if let Ok(Some(view)) = view {
            self.operate(edit(&view));
        }
    }
}

#[derive(Clone, Copy)]
pub struct ViewData {
    editor: Editor,
    view: Kept,
    database: RelatedContent<DatabaseContent>,
    pub database_id: Memo<Option<Uuid>>,
    pub inverses: Memo<Vec<Inverse>>,
    /// Each row as the database's content holds it, under a signal of its own.
    pub rows: KeyedStore<ObjectId, Rc<DatabaseRow>>,
    placing: Placing,
    order: Memo<Vec<SortedItem<ObjectId, Place>>>,
    pub prefix: Memo<String>,
    pub title_field: Memo<Option<Uuid>>,
    pub fields: Memo<Vec<DatabaseField>>,
    pub labels: Reader<BlockLabels>,
    pub kind: Memo<DatabaseViewKind>,
    /// The first of what the rows are sorted by, which is what the view's settings set.
    pub sort: Memo<Option<(ColumnRef, SortDirection)>>,
    pub filter_items: Memo<Vec<(ObjectId, ViewFilter)>>,
    pub group_by: Memo<Option<Uuid>>,
    pub hidden_fields: Memo<Vec<Uuid>>,
    /// The fields a spreadsheet has columns of: those that are not hidden, and the title.
    pub columns: Memo<Vec<DatabaseField>>,
    /// The columns that were drawn wider or narrower than their type says (`column_width`).
    pub widths: Memo<BTreeMap<Uuid, f32>>,
    pub show_empty_groups: Memo<bool>,
    pub defaults: Memo<Vec<(Uuid, DatabaseValue)>>,
    pub search: Signal<String>,
    pub toggled: Signal<HashSet<GroupKey>>,
    pub views: Memo<Vec<(Uuid, String)>>,
    pub name: Memo<String>,
    pub groups: Memo<Vec<Group>>,
    pub lines: Memo<Vec<Line>>,
    pub scatter_x: Memo<Option<Uuid>>,
    pub scatter_y: Memo<Option<Uuid>>,
    pub calendar_start: Memo<Option<Uuid>>,
    pub calendar_end: Memo<Option<Uuid>>,
    pub selected: Signal<Option<Selection>>,
    /// Where the selected line is among `lines`, or was when it left them.
    selected_at: Signal<usize>,
    /// The row whose clearing selected the blank line it left, selected again if it comes back.
    cleared: Signal<Option<(ObjectId, Line)>>,
    /// Whether what the view keeps (its kind, filters, order and columns) takes no change here.
    pub view_read_only: Memo<bool>,
    /// Whether that is as a newer version changed it into what this one does not read.
    pub view_locked: Memo<bool>,
    /// Whether the table's rows, fields and prefix take none, which a view that is a block of its
    /// own does not say.
    pub table_read_only: Memo<bool>,
    pub reorderable: Memo<bool>,
    pub sharing_prefix: Memo<Vec<Uuid>>,
    /// The tabs of its editor.
    pub layout: DockingLayout<&'static str>,
    /// Whether one of them is of the table's fields (`open_fields`).
    pub fields_open: Signal<bool>,
}

impl ViewData {
    /// The view of its own of the table `editor` is of.
    pub fn of_table(editor: Editor) -> Data {
        let table = editor.block_id();
        let view = Kept::Table(editor.content_signal(table));
        Self::new(editor, view, create_memo(move || Some(table)))
    }

    /// The view that is the block `editor` is of.
    pub fn of_view(editor: Editor) -> Data {
        let view = Kept::Block(editor.content_signal(editor.block_id()));
        let database = view.field(DatabaseView::DATABASE);
        let database = create_memo(move || database.get().map(Uuid::from));
        Self::new(editor, view, database)
    }

    fn new(editor: Editor, view: Kept, database_id: Memo<Option<Uuid>>) -> Data {
        let database = RelatedContent::<DatabaseContent>::following(editor, database_id);

        let rows = database.keyed(ObjectId::ROOT, Database::ROWS);
        let found_inverses = watch_inverses(editor, database_id);
        let inverses = create_memo(move || found_inverses.get().unwrap_or_default());
        let prefix = database.field(ObjectId::ROOT, Database::PREFIX);
        let prefix = create_memo(move || prefix.get());
        let read_only = create_memo(move || !editor.editable().get());
        let view_locked = view.locked();
        let view_read_only = create_memo(move || read_only.get() || view_locked.get());
        let table_read_only = match view {
            Kept::Table(_) => read_only,
            Kept::Block(_) => create_memo(move || {
                let table = database_id.get();
                !table.is_some_and(|table| editor.can_edit(table).get())
            }),
        };
        let sharing_prefix = keep_registered(editor, database_id, prefix, table_read_only);
        let own_fields = watch_fields(database.objects(ObjectId::ROOT, Database::FIELDS));
        let named = database.field(ObjectId::ROOT, Database::TITLE);
        let title_field = watch_title(own_fields, named);
        let fields = create_memo(move || {
            let mut fields = own_fields.get();
            fields.extend(
                inverses.with(|inverses| inverses.iter().map(Inverse::field).collect::<Vec<_>>()),
            );
            fields
        });
        let kind = view.field(DatabaseView::KIND);
        let sorts = view.objects(DatabaseView::SORTS);
        let sorts = create_memo(move || {
            sorts.with(|sorts| {
                let sorts = sorts.iter().filter_map(|(_, sort)| sort.read());
                sorts.collect::<Vec<(ColumnRef, SortDirection)>>()
            })
        });
        let sort = create_memo(move || sorts.with(|sorts| sorts.first().copied()));
        let group_by = view.column(DatabaseView::GROUP_BY);
        let hidden = view.field(DatabaseView::HIDDEN);
        let hidden_fields = create_memo(move || {
            hidden.with(|hidden| {
                DatabaseView::of_columns(hidden)
                    .into_keys()
                    .collect::<Vec<Uuid>>()
            })
        });
        let columns = create_memo(move || {
            let title = title_field.get();
            let mut columns = fields.get();
            hidden_fields.with(|hidden| {
                columns.retain(|field| Some(field.id) == title || !hidden.contains(&field.id));
            });
            columns
        });
        let widths = view.field(DatabaseView::WIDTHS);
        let widths = create_memo(move || {
            widths.with(|widths| {
                let widths = DatabaseView::of_columns(widths).into_iter();
                let widths = widths.filter(|(_, held)| held.width > 0.0);
                let widths = widths.map(|(column, held)| (column, held.width as f32));
                widths.collect::<BTreeMap<Uuid, f32>>()
            })
        });
        let show_empty_groups = view.field(DatabaseView::LIST_SHOWS_EMPTY_GROUPS);
        let defaults = create_memo(move || own_fields.with(|fields| defaults(fields)));
        let scatter_x = view.column(DatabaseView::SCATTER_X);
        let scatter_y = view.column(DatabaseView::SCATTER_Y);
        let calendar_start = view.column(DatabaseView::CALENDAR_START);
        let calendar_end = view.column(DatabaseView::CALENDAR_END);
        let filter_items = view.objects(DatabaseView::FILTERS);
        let filter_items = create_memo(move || {
            filter_items.with(|items| {
                items
                    .iter()
                    .map(|(id, filter)| (*id, ViewFilter::clone(filter)))
                    .collect::<Vec<(ObjectId, ViewFilter)>>()
            })
        });
        let filters = create_memo(move || {
            filter_items.with(|items| {
                items
                    .iter()
                    .map(|(_, filter)| filter.clone())
                    .collect::<Vec<ViewFilter>>()
            })
        });
        let targets = create_memo(move || fields.with(|fields| relation_targets(fields)));
        let labels = create_signal(BlockLabels::default());
        watch_row_labels(editor, targets, labels);
        let linked = watch_database_blocks(
            editor,
            database_id,
            BlockQuery::References,
            move |references| {
                let types = editor.block_types().get();
                references
                    .into_iter()
                    .map(|reference| (reference.id, reference.label(types.as_ref())))
                    .collect::<HashMap<Uuid, BlockLabel>>()
            },
        );
        create_binding(move || {
            let linked = linked.get();
            labels.update(|labels| labels.blocks = linked);
        });
        let labels = Reader::from(labels);

        let selected = create_signal(None::<Selection>);
        let search = create_signal(String::new());
        let toggled = create_signal(HashSet::<GroupKey>::new());
        let views = watch_views(editor, database_id);
        let name = watch_name(editor, database_id);
        let arrangement = create_memo(move || {
            let table = kind.get() == DatabaseViewKind::Spreadsheet;
            fields.with(|fields| {
                let field = |id: Uuid| fields.iter().find(|field| field.id == id).cloned();
                let sorts: Vec<(SortDirection, DatabaseField)> = (sorts.get().iter())
                    .filter_map(|(column, direction)| Some((*direction, field(column.id())?)))
                    .collect();
                let group = group_by
                    .get()
                    .filter(|_| !table)
                    .and_then(field)
                    .filter(groupable);
                let filters = filters.get();
                let reads = |id: Uuid| {
                    sorts.iter().any(|(_, field)| field.id == id)
                        || group.as_ref().is_some_and(|field| field.id == id)
                        || filters
                            .iter()
                            .any(|filter| filter.column.map(ColumnRef::id) == Some(id))
                };
                Arrangement {
                    reads_inverses: inverses
                        .with(|inverses| inverses.iter().any(|inverse| reads(inverse.id))),
                    fields: fields.clone(),
                    filters,
                    sorts,
                    group,
                    search: search.get(),
                    title: title_field.get(),
                    prefix: prefix.get(),
                }
            })
        });
        let placing = Placing {
            arrangement,
            inverses,
            labels,
        };
        let order = rows.sorted_by_key(move |id, row| placing.place(*id, row));
        let groups = create_memo(move || {
            let show_empty = show_empty_groups.get() || kind.get() == DatabaseViewKind::Kanban;
            arrangement.with(|arrangement| {
                placing.with_labels(arrangement, |labels| {
                    order.with(|order| arrangement.groups(order, labels, show_empty))
                })
            })
        });
        let blank = create_memo(
            move || match selected.get().map(|selection| selection.line) {
                Some(Line::New(at)) => at + 2,
                _ => 1,
            },
        );
        let lines = create_memo(move || {
            groups.with(|groups| {
                let rows = groups.iter().flat_map(|group| &group.rows).copied();
                rows.map(Line::Row)
                    .chain((0..blank.get()).map(Line::New))
                    .collect::<Vec<Line>>()
            })
        });

        let selected_at = create_signal(0);
        let cleared = create_signal(None);
        create_effect(move || {
            let Some(Selection { line, field }) = selected.get() else {
                return;
            };
            if let Some((row, left)) = cleared.get() {
                rows.keys().track();
                if left != line {
                    cleared.set(None);
                } else if rows.contains(&row) {
                    // Undone.
                    let line = Line::Row(row);
                    selected.set(Some(Selection { line, field }));
                    return;
                }
            }
            if let Line::Row(row) = line {
                rows.keys().track();
                if !rows.contains(&row) {
                    // Someone else removed it, or an undo did.
                    selected.set(None);
                    return;
                }
            }
            let at = lines.with(|lines| lines.iter().position(|shown| *shown == line));
            if let Some(at) = at {
                selected_at.set(at);
            }
        });

        let reorderable = create_memo(move || !table_read_only.get() && sort.get().is_none());

        Self {
            editor,
            view,
            database,
            database_id,
            inverses,
            rows,
            placing,
            order,
            prefix,
            title_field,
            fields,
            labels,
            kind,
            sort,
            filter_items,
            group_by,
            hidden_fields,
            columns,
            widths,
            show_empty_groups,
            defaults,
            search,
            groups,
            lines,
            toggled,
            views,
            name,
            scatter_x,
            scatter_y,
            calendar_start,
            calendar_end,
            selected,
            selected_at,
            cleared,
            view_read_only,
            view_locked,
            table_read_only,
            reorderable,
            sharing_prefix,
            layout: DockingLayout::new(),
            fields_open: create_signal(false),
        }
    }

    pub fn editor(&self) -> Editor {
        self.editor
    }

    /// The row as shown, with what rows of other databases put in it.
    pub fn row(&self, id: ObjectId) -> Option<Rc<DatabaseRow>> {
        let Some(row) = self.rows.try_get(&id) else {
            // It may come back, by an undo.
            self.rows.keys().track();
            return None;
        };
        Some(shown_row(row.get(), id, self.inverses))
    }

    /// Every row the view shows, in order.
    pub fn shown_rows(&self) -> Vec<(ObjectId, Rc<DatabaseRow>)> {
        self.groups.with(|groups| {
            let rows = groups.iter().flat_map(|group| &group.rows);
            rows.filter_map(|id| Some((*id, self.row(*id)?))).collect()
        })
    }

    /// Where a line is among the database's rows and the lines past them.
    pub fn index(&self, line: Line) -> usize {
        self.rows.keys().with(|ids| match line {
            Line::Row(row) => ids.iter().position(|id| *id == row).unwrap_or(ids.len()),
            Line::New(at) => ids.len() + at,
        })
    }

    pub fn select(&self, line: Line, field: Option<Uuid>) {
        self.selected.set(Some(Selection { line, field }));
    }

    /// Selects the cell `rows` down and `columns` across, or the first with none selected. From a
    /// row that left the view, down is the line now in its place.
    pub fn step_selection(&self, rows: isize, columns: isize) {
        let fields = self.columns.get_untracked();
        let step = |at: Option<usize>, by: isize, count: usize| match at {
            Some(at) => at.saturating_add_signed(by).min(count.saturating_sub(1)),
            None => 0,
        };
        let selected = self.selected.get_untracked();
        let field = selected.map(|selected| {
            let column = |id| fields.iter().position(|field| field.id == id);
            selected.field.and_then(column).unwrap_or(0)
        });
        let line = self.lines.with_untracked(|lines| {
            let Some(selected) = selected else {
                return lines.first().copied();
            };
            if rows == 0 {
                return Some(selected.line);
            }
            let (at, rows) = match lines.iter().position(|line| *line == selected.line) {
                Some(at) => (at, rows),
                None => (
                    self.selected_at.get_untracked(),
                    rows - rows.max(0).signum(),
                ),
            };
            lines.get(step(Some(at), rows, lines.len())).copied()
        });
        if let (Some(line), Some(field)) = (line, fields.get(step(field, columns, fields.len()))) {
            self.select(line, Some(field.id));
        }
    }

    /// Which of the table's columns `field` is, those a view hides counted too: what a cell is
    /// called is the same in every view.
    pub fn position(&self, field: Uuid) -> Option<usize> {
        self.fields
            .with(|fields| fields.iter().position(|held| held.id == field))
    }

    pub fn deselect(&self) {
        self.selected.set(None);
    }

    /// The view in the content `operate_view` edits.
    pub fn view_id(&self) -> ObjectId {
        self.view.id()
    }

    pub fn operate_view(&self, edit: Edit) {
        self.view.operate(edit);
    }

    pub fn sort_by(&self, sort: Option<(ColumnRef, SortDirection)>) {
        self.view.edit(|view| view.set_sort(self.view_id(), sort));
    }

    pub fn set_hidden(&self, column: ColumnRef, hidden: bool) {
        self.view
            .edit(|view| view.set_hidden(self.view_id(), column, hidden));
    }

    pub fn set_search(&self, query: String) {
        self.search.set(query);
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
        self.select(Line::Row(row), self.title_field.get_untracked());
        if self.kind.get_untracked() != DatabaseViewKind::Spreadsheet {
            self.layout.open(&ROW);
        }
    }

    pub fn selected_row(&self) -> Option<ObjectId> {
        let Line::Row(row) = self.selected.get()?.line else {
            return None;
        };
        self.rows.keys().track();
        self.rows.contains(&row).then_some(row)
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
        let editor = self.editor;
        let container = editor
            .info(self.editor.block_id())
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
        self.editor
            .open(OpenRequest::of(created, DatabaseViewContent::CONTENT_TYPE));
    }

    pub fn open_view(&self, view: Uuid) {
        let shown = match self.database_id.get_untracked() == Some(view) {
            true => DatabaseContent::CONTENT_TYPE,
            false => DatabaseViewContent::CONTENT_TYPE,
        };
        if view != self.editor.block_id() {
            self.editor.open(OpenRequest::of(view, shown));
        }
    }

    pub fn table(&self) -> RelatedContent<DatabaseContent> {
        self.database
    }

    /// Shows the table's fields beside it, to change them.
    pub fn open_fields(&self) {
        self.fields_open.set(true);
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
            self.editor
                .open(OpenRequest::of(page, TextContent::CONTENT_TYPE));
        }
    }

    /// What a row made now is made by. A local account, which offers no sharing, has no name to give.
    fn made(&self) -> Made {
        let account = self.editor.offers_share().then(|| self.editor.account_id());
        Made::new(be_sdk_beui::be_sdk::wall_clock(), account)
    }

    pub fn add_row(&self, values: Vec<(Uuid, CellValue)>) -> ObjectId {
        let (row, edit) = Database::add_row(self.made(), values);
        self.database.operate(edit);
        row
    }

    pub fn move_row(&self, row: ObjectId, group: GroupKey, after: Option<ObjectId>) {
        let Some((value, first)) = self.groups.with_untracked(|groups| {
            let group = groups.iter().find(|held| held.key == group)?;
            Some((
                group.value(),
                group.rows.iter().copied().find(|shown| *shown != row),
            ))
        }) else {
            return;
        };
        let placed = self
            .reorderable
            .get_untracked()
            .then(|| self.place(row, after, first))
            .flatten();
        let field = self
            .group_by
            .get_untracked()
            .filter(|_| group != GroupKey::All);
        let mut edit = Edit::default();
        if let Some(field) = field {
            let current = untrack(|| self.row(row))
                .and_then(|row| self.with_field(field, |known| row.cell(known))?);
            if current != value {
                if untrack(|| self.is_locked(row, field)) {
                    return;
                }
                match self.is_inverse(field) {
                    true => self.set_value(row, field, value),
                    false => edit
                        .0
                        .extend(self.value_edit(row, field, value).unwrap_or_default().0),
                }
            }
        }
        edit.0.extend(placed.unwrap_or_default().0);
        if !edit.0.is_empty() {
            self.database.operate(edit);
        }
    }

    /// Whether `row` put in `group` after `after` is not there already.
    pub fn moves(&self, row: ObjectId, group: GroupKey, after: Option<ObjectId>) -> bool {
        self.groups.with_untracked(|groups| {
            let Some(group) = groups.iter().find(|held| held.key == group) else {
                return false;
            };
            let at = group.rows.iter().position(|shown| *shown == row);
            at.is_none_or(|at| {
                let before = at.checked_sub(1).map(|before| group.rows[before]);
                after != Some(row) && after != before
            })
        })
    }

    pub fn slot_in(&self, row: ObjectId, group: GroupKey) -> Option<usize> {
        let field = self.group_by.get_untracked()?;
        let (value, others) = self.groups.with_untracked(|groups| {
            let group = groups.iter().find(|held| held.key == group)?;
            let others = self.order.with_untracked(|order| {
                let first = group.rows.first();
                let start = order.iter().position(|shown| Some(&shown.key) == first);
                let shown = &order[start.unwrap_or(0)..][..group.rows.len()];
                let others = shown.iter().filter(|shown| shown.key != row);
                others
                    .cloned()
                    .collect::<Vec<SortedItem<ObjectId, Place>>>()
            });
            Some((group.value(), others))
        })?;
        untrack(|| {
            let mut moved = self.row(row)?.as_ref().clone();
            let mut cells = cells_of(&moved.values, &moved.links);
            cells.remove(&field);
            cells.extend(value.map(|value| (field, value)));
            (moved.values, moved.links) = stored(cells);
            let target = self.placing.place(row, &Rc::new(moved));
            let index = self.index(Line::Row(row));
            (!target.hidden).then(|| {
                others.partition_point(|other| match other.sort.sort.cmp(&target.sort) {
                    Ordering::Equal => self.index(Line::Row(other.key)) < index,
                    order => order.is_lt(),
                })
            })
        })
    }

    fn place(
        &self,
        row: ObjectId,
        after: Option<ObjectId>,
        first: Option<ObjectId>,
    ) -> Option<Edit> {
        if after == Some(row) {
            return None;
        }
        self.rows.keys().with_untracked(|ids| {
            let before = |at: usize| ids[..at].iter().rev().copied().find(|id| *id != row);
            let wanted = match after {
                Some(after) => Some(after),
                None => before(ids.iter().position(|id| Some(*id) == first)?),
            };
            let current = before(ids.iter().position(|id| *id == row)?);
            (current != wanted).then(|| Database::move_row(row, wanted))
        })
    }

    /// How wide the spreadsheet draws `field`.
    pub fn width(&self, field: &DatabaseField) -> f32 {
        let drawn = self.widths.with(|widths| widths.get(&field.id).copied());
        drawn.unwrap_or_else(|| column_width(field.field_type))
    }

    /// What a view stores to name `field`, if it is shown.
    pub fn column(&self, field: Option<Uuid>) -> Option<ColumnRef> {
        self.with_field(field?, DatabaseField::column)
    }

    fn is_inverse(&self, field: Uuid) -> bool {
        self.inverses
            .with_untracked(|inverses| inverses.iter().any(|inverse| inverse.id == field))
    }

    /// Why this build does not read `row`'s cell of `field`, if it does not, or not as the field
    /// is a newer version's.
    pub fn misread(&self, row: ObjectId, field: Uuid) -> Option<Misread> {
        self.with_field(field, |known| known.misread.filter(|_| known.is_newer()))
            .flatten()
            .or_else(|| self.row(row)?.misread(field))
    }

    /// Whether `row`'s cell of `field` takes no change here (`DatabaseField::locks`).
    pub fn is_locked(&self, row: ObjectId, field: Uuid) -> bool {
        self.row(row).is_some_and(|row| {
            self.with_field(field, |known| known.locks(&row))
                .unwrap_or(row.misread(field) == Some(Misread::Newer))
        })
    }

    fn with_field<T>(&self, field: Uuid, read: impl FnOnce(&DatabaseField) -> T) -> Option<T> {
        self.fields
            .with(|fields| fields.iter().find(|known| known.id == field).map(read))
    }

    pub fn set_value(&self, row: ObjectId, field: Uuid, value: Option<CellValue>) {
        if untrack(|| self.is_locked(row, field)) {
            return;
        }
        let inverse = self.inverses.with_untracked(|inverses| {
            inverses.iter().find(|inverse| inverse.id == field).cloned()
        });
        if let Some(inverse) = inverse {
            self.set_inverse(&inverse, row, value);
            return;
        }
        if let Some(edit) = self.value_edit(row, field, value) {
            self.database.operate(edit);
        }
    }

    fn value_edit(&self, row: ObjectId, field: Uuid, value: Option<CellValue>) -> Option<Edit> {
        let held = self
            .database
            .read(|database| database.read::<DatabaseRow>(row))??;
        Some(held.set_cell(row, field, value, self.made()))
    }

    pub fn set_prefix(&self, prefix: String) {
        self.database.operate(Database::set_prefix(prefix));
    }

    pub fn page_of(&self, row: ObjectId) -> Option<Uuid> {
        self.database
            .read(|database| database.field(row, DatabaseRow::PAGE))?
            .map(|page| page.0)
    }

    pub fn create_page(&self, row: ObjectId, name: String) -> Option<Uuid> {
        let database = self.database_id.get_untracked()?;
        let page = self.editor.create_block(
            NewBlock::of(&TextBlock::new("").content(), BlockParent::Block(database)).named(name),
        );
        let mut edit = Database::set_page(row, Some(page));
        let held = self
            .database
            .read(|database| database.read::<DatabaseRow>(row));
        if let Some(held) = held.flatten() {
            edit.0.extend(held.filled(row, self.made()).0);
        }
        self.database.operate(edit);
        Some(page)
    }

    pub fn remove_row(&self, row: ObjectId) {
        if let Some(page) = self.page_of(row) {
            self.editor.set_parent(page, BlockParent::Detached);
        }
        if untrack(|| self.selected_row()) == Some(row) {
            self.deselect();
        }
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let removed = self.fields.with_untracked(|fields| {
            self.database
                .read(|content| Database::remove_row_and_links(content, database, fields, row))
        });
        if let Some(edit) = removed {
            self.database.operate(edit);
        }
    }

    fn set_inverse(&self, inverse: &Inverse, row: ObjectId, value: Option<CellValue>) {
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let wanted = value.map_or_else(Vec::new, CellValue::links);
        let target = RowRef {
            database,
            row: row.as_uuid(),
        };
        let source = self
            .editor
            .content_signal::<DatabaseContent>(inverse.source);
        // A link to this row is written in the row it is from, whose cell only a newer version
        // may read.
        let locked = |link: &RowRef| {
            let row = ObjectId::from_uuid(link.row);
            let cell =
                source.read(|rows| rows.field(row, DatabaseRow::VALUES).misread(&inverse.field));
            cell.ok().flatten() == Some(Misread::Newer)
        };
        if wanted.iter().any(locked) {
            return;
        }
        let edit = inverse.edits(target, &wanted, &self.made(), |row| {
            source.read(|rows| rows.read::<DatabaseRow>(row)).ok()?
        });
        if !edit.0.is_empty() {
            source.operate(edit);
        }
    }

    /// Sets the cell, or clears it. The selection follows the line it is on: a blank one typed
    /// in is a row then, and the last row, once blank, a blank line.
    pub fn set_cell(&self, line: Line, field: Uuid, value: Option<CellValue>) {
        let now = match (line, value) {
            (Line::Row(row), Some(value)) => {
                self.set_value(row, field, Some(value));
                None
            }
            (Line::Row(row), None) => {
                let left = self.clear_cell(row, field);
                self.cleared.set(left.map(|left| (row, left)));
                left
            }
            (Line::New(_), None) => None,
            (Line::New(at), Some(value)) => self.fill_line(at, field, value),
        };
        let selected = self.selected.get_untracked();
        if let Some(selected) = selected.filter(|selected| selected.line == line)
            && let Some(now) = now
        {
            self.select(now, selected.field);
        }
    }

    /// The blank line where the row was, if it was the last with something in it and is gone.
    fn clear_cell(&self, row: ObjectId, field: Uuid) -> Option<Line> {
        if untrack(|| self.is_locked(row, field)) {
            return None;
        }
        let index = untrack(|| self.index(Line::Row(row)));
        let edit = self
            .database
            .read(|database| Database::set_cell(database, self.made(), index, field, None))?;
        self.database.operate(edit);
        let left = self.rows.keys().with_untracked(Vec::len);
        (!self.rows.contains(&row)).then(|| Line::New(index - left))
    }

    /// The row made of the blank line, with those the lines before it became.
    fn fill_line(&self, at: usize, field: Uuid, value: CellValue) -> Option<Line> {
        let index = untrack(|| self.index(Line::New(at)));
        let edit = self.database.read(|database| {
            Database::set_cell(database, self.made(), index, field, Some(value))
        })?;
        self.database.operate(edit);
        let made = self
            .rows
            .keys()
            .with_untracked(|ids| ids.get(index).copied());
        made.map(Line::Row)
    }

    pub fn pick_value(&self, line: Line, request: DatabaseBlockPickRequest) {
        let Some(name) = self.fields.with_untracked(|fields| {
            fields
                .iter()
                .find(|field| field.id == request.field_id)
                .map(|field| field.name.clone())
        }) else {
            return;
        };
        let data = *self;
        self.editor.pick_block(
            value_block_filter(&name, request),
            request.anchor,
            move |picked| {
                let value = DatabaseValue::Block(picked.block_id);
                data.set_cell(line, request.field_id, Some(value.into()));
            },
        );
    }
}

fn shown_row(
    mut row: Rc<DatabaseRow>,
    id: ObjectId,
    inverses: Memo<Vec<Inverse>>,
) -> Rc<DatabaseRow> {
    let id = id.as_uuid();
    inverses.with(|inverses| {
        for inverse in inverses.iter().filter(|held| held.rows.contains_key(&id)) {
            inverse.show_on(Rc::make_mut(&mut row), id);
        }
    });
    row
}

pub fn value_block_filter(field_name: &str, request: DatabaseBlockPickRequest) -> BlockFilter {
    BlockFilter {
        name: field_name.to_owned(),
        block_types: request.block_type.into_iter().collect(),
        ..BlockFilter::default()
    }
}

fn watch_database_blocks<T: Clone + PartialEq + Default + 'static>(
    editor: Editor,
    database_id: Memo<Option<Uuid>>,
    query: fn(Uuid) -> BlockQuery,
    derive: impl Fn(Vec<BlockInfo>) -> T + 'static,
) -> Memo<T> {
    let found = create_signal(T::default());
    let derive = Rc::new(derive);
    create_binding(move || {
        let Some(database_id) = database_id.get() else {
            return;
        };
        let list = editor.blocks(query(database_id));
        let derive = Rc::clone(&derive);
        create_binding(move || {
            if let Ok(blocks) = list.get() {
                found.set(derive(blocks));
            }
        });
    });
    create_memo(move || found.get())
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
