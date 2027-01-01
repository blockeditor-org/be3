use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use be_sdk_beui::be_block_content::be_block_model::{FieldRef, List, Model, ReadWhole};
use be_sdk_beui::be_block_content::{BlockContent as _, Edit, Misread, ObjectId, Touched};
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{GridPick, GridSelection};
use be_sdk_beui::{
    BlockFilter, BlockInfo, BlockQuery, ContentProjection, Editor, EditorExt, LiveExt, Objects,
    RelatedContent,
};
use be_sdk_database::{
    DatabaseBlockPickRequest, relation_targets, watch_fields, watch_inverses, watch_row_labels,
    watch_title,
};
use be_sdk_formula::Function;
use be_type_database::database::{
    CellValue, Database, DatabaseContent, DatabaseRow, DatabaseValue, Inverse, Made, RowRef,
    cells_of, stored,
};
use be_type_database::database_schema::{DatabaseField, defaults};
use be_type_database::database_view::{
    ColumnRef, DatabaseView, DatabaseViewContent, DatabaseViewKind, SortDirection, ViewFilter,
};
use uuid::Uuid;

mod cells;
mod formulas;
mod totals;
pub(crate) mod typing;

use crate::groups::{Arrangement, Group, GroupKey, Place, groupable};
use crate::sheets::{Around, Sheets, WorkedRow, Working};
use crate::sort::{BlockLabels, column_width};
use be_sdk_ui_database::DatabaseValueChange;
use be_type_database::style::StylePart;
use cells::SetCell;
use formulas::Waiting;
pub use totals::{TOTALS, Total};

/// A line of the table: a row, or one of the blank lines past the last, counted from 0, where
/// typing makes a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Row(ObjectId),
    New(usize),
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

/// A table as a view shows it: its fields, its rows in the view's order, and the cells selected.
/// What is done to them goes through it.
#[derive(Clone, Copy)]
pub struct TableView {
    editor: Editor,
    view: Kept,
    database: RelatedContent<DatabaseContent>,
    pub database_id: Memo<Option<Uuid>>,
    pub inverses: Memo<Vec<Inverse>>,
    /// Each row with what its formulas come to, under a signal of its own.
    pub rows: KeyedStore<ObjectId, WorkedRow>,
    sheets: Sheets,
    /// Where each row is among the table's own, whatever the view's order.
    places: Memo<HashMap<ObjectId, usize>>,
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
    /// What stands below each column that has something there.
    pub totals: Memo<BTreeMap<Uuid, Function>>,
    pub show_empty_groups: Memo<bool>,
    pub defaults: Memo<Vec<(Uuid, DatabaseValue)>>,
    pub search: Signal<String>,
    pub groups: Memo<Vec<Group>>,
    pub lines: Memo<Vec<Line>>,
    /// The cells as a grid has them, and the selected one: also the row that is open.
    pub cells: GridSelection<Line, Uuid>,
    /// The row whose clearing selected the blank line it left, selected again if it comes back.
    cleared: Signal<Option<(ObjectId, Line)>>,
    waiting: Signal<Vec<Waiting>>,
    /// Whether another table names this one, and its formulas may name rows of it.
    named_by_others: Memo<bool>,
    /// Whether what the view keeps (its kind, filters, order and columns) takes no change here.
    pub view_read_only: Memo<bool>,
    /// Whether that is as a newer version changed it into what this one does not read.
    pub view_locked: Memo<bool>,
    /// Whether the table's rows, fields and prefix take none, which a view that is a block of its
    /// own does not say.
    pub table_read_only: Memo<bool>,
    pub reorderable: Memo<bool>,
}

impl TableView {
    /// The view of its own of the table `editor` is of.
    pub fn of_table(editor: Editor) -> Self {
        let table = editor.block_id();
        let view = Kept::Table(editor.content_signal(table));
        Self::new(editor, view, create_memo(move || Some(table)))
    }

    /// The view that is the block `editor` is of.
    pub fn of_view(editor: Editor) -> Self {
        let view = Kept::Block(editor.content_signal(editor.block_id()));
        let database = view.field(DatabaseView::DATABASE);
        let database = create_memo(move || database.get().map(Uuid::from));
        Self::new(editor, view, database)
    }

    fn new(editor: Editor, view: Kept, database_id: Memo<Option<Uuid>>) -> Self {
        let database = RelatedContent::<DatabaseContent>::following(editor, database_id);

        let inverses = known_inverses(editor, database_id);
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
        let totals = totals::watch_totals(view);
        let show_empty_groups = view.field(DatabaseView::LIST_SHOWS_EMPTY_GROUPS);
        let defaults = create_memo(move || own_fields.with(|fields| defaults(fields)));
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
        let labels = watch_labels(editor, database_id, fields);
        let around = Around { inverses, labels };
        let sheets = Sheets::new(editor, database_id, around, move |table| {
            let table = create_memo(move || Some(table));
            let content = RelatedContent::<DatabaseContent>::following(editor, table);
            let fields = watch_fields(content.objects(ObjectId::ROOT, Database::FIELDS));
            Around {
                inverses: known_inverses(editor, table),
                labels: watch_labels(editor, table, fields),
            }
        });
        let rows = sheets.rows();
        let places = create_memo(move || {
            rows.keys().with(|rows| {
                let places = rows.iter().enumerate();
                places
                    .map(|(at, row)| (*row, at))
                    .collect::<HashMap<_, _>>()
            })
        });

        let selected = create_signal(None::<GridPick<Line, Uuid>>);
        let search = create_signal(String::new());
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
        let order = rows.sorted_by_key(move |id, row| placing.place(*id, &row.row));
        let groups = create_memo(move || {
            let show_empty = show_empty_groups.get() || kind.get() == DatabaseViewKind::Kanban;
            arrangement.with(|arrangement| {
                placing.with_labels(arrangement, |labels| {
                    order.with(|order| arrangement.groups(order, labels, show_empty))
                })
            })
        });
        let blank = create_memo(move || match selected.get().map(|picked| picked.row) {
            Some(Line::New(at)) => at + 2,
            _ => 1,
        });
        let lines = create_memo(move || {
            groups.with(|groups| {
                let rows = groups.iter().flat_map(|group| &group.rows).copied();
                rows.map(Line::Row)
                    .chain((0..blank.get()).map(Line::New))
                    .collect::<Vec<Line>>()
            })
        });

        let held = create_memo(move || lines.with(|lines| cells::rows_in(lines)));
        let keys = create_memo(move || {
            columns.with(|columns| columns.iter().map(|field| field.id).collect::<Vec<Uuid>>())
        });
        let cells = GridSelection::new(selected, lines, held, keys);
        let cleared = create_signal(None);
        create_effect(move || {
            let Some(GridPick { row: line, column }) = selected.get() else {
                return;
            };
            if let Some((row, left)) = cleared.get() {
                rows.keys().track();
                if left != line {
                    cleared.set(None);
                } else if rows.contains(&row) {
                    // Undone.
                    let line = Line::Row(row);
                    selected.set(Some(GridPick { row: line, column }));
                    return;
                }
            }
            if let Line::Row(row) = line {
                rows.keys().track();
                if !rows.contains(&row) {
                    // Someone else removed it, or an undo did.
                    selected.set(None);
                }
            }
        });

        let reorderable = create_memo(move || !table_read_only.get() && sort.get().is_none());

        let named_by_others =
            watch_database_blocks(editor, database_id, BlockQuery::Backrefs, move |blocks| {
                let mut blocks = blocks.iter();
                blocks.any(|block| {
                    block.block_type == DatabaseContent::CONTENT_TYPE
                        && Some(block.id) != database_id.get_untracked()
                })
            });

        let table = Self {
            editor,
            view,
            database,
            database_id,
            inverses,
            rows,
            sheets,
            places,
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
            totals,
            show_empty_groups,
            defaults,
            search,
            groups,
            lines,
            cells,
            cleared,
            waiting: create_signal(Vec::new()),
            named_by_others,
            view_read_only,
            view_locked,
            table_read_only,
            reorderable,
        };
        table.settle_waiting();
        table.seek_as_typed();
        table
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
        Some(shown_row(row.get().row, id, self.inverses))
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
        self.places.with(|places| match line {
            Line::Row(row) => places.get(&row).copied().unwrap_or(places.len()),
            Line::New(at) => places.len() + at,
        })
    }

    /// Which of the table's columns `field` is, those a view hides counted too: what a cell is
    /// called is the same in every view.
    pub fn position(&self, field: Uuid) -> Option<usize> {
        self.fields
            .with(|fields| fields.iter().position(|held| held.id == field))
    }

    /// The view in the content `operate_view` edits.
    pub fn view_id(&self) -> ObjectId {
        self.view.id()
    }

    /// The column that `field` of the view names.
    pub fn named_column(
        &self,
        field: FieldRef<DatabaseView, Option<ColumnRef>>,
    ) -> Memo<Option<Uuid>> {
        self.view.column(field)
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

    pub fn set_width(&self, column: ColumnRef, width: f32) {
        self.view
            .edit(|view| view.set_width(self.view_id(), column, width.into()));
    }

    pub fn set_search(&self, query: String) {
        self.search.set(query);
    }

    pub fn selected_row(&self) -> Option<ObjectId> {
        let Line::Row(row) = self.cells.picked.get()?.row else {
            return None;
        };
        self.rows.keys().track();
        self.rows.contains(&row).then_some(row)
    }

    pub fn table(&self) -> RelatedContent<DatabaseContent> {
        self.database
    }

    /// What a row made now is made by. A local account, which offers no sharing, has no name to give.
    pub fn made(&self) -> Made {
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
                if untrack(|| self.is_held(row, field)) {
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
        let set = self.widths.with(|widths| widths.get(&field.id).copied());
        set.unwrap_or_else(|| column_width(field.field_type))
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

    /// What `row`'s cell of `field` is worked out from, if it is.
    pub fn working(&self, row: ObjectId, field: Uuid) -> Option<Working> {
        let Some(row) = self.rows.try_get(&row) else {
            self.rows.keys().track();
            return None;
        };
        row.with(|row| row.working(field).cloned())
    }

    /// Whether `row`'s cell of `field` can't be set to a value here: it is locked, or worked out from
    /// a formula.
    pub fn is_held(&self, row: ObjectId, field: Uuid) -> bool {
        self.is_locked(row, field) || self.working(row, field).is_some()
    }

    /// Whether `row`'s cell of `field` takes no change here (`DatabaseField::locks`).
    pub(crate) fn is_locked(&self, row: ObjectId, field: Uuid) -> bool {
        self.row(row).is_some_and(|row| {
            self.with_field(field, |known| known.locks(&row))
                .unwrap_or(row.misread(field) == Some(Misread::Newer))
        })
    }

    pub(crate) fn with_field<T>(
        &self,
        field: Uuid,
        read: impl FnOnce(&DatabaseField) -> T,
    ) -> Option<T> {
        self.fields
            .with(|fields| fields.iter().find(|known| known.id == field).map(read))
    }

    pub fn set_value(&self, row: ObjectId, field: Uuid, value: Option<CellValue>) {
        if untrack(|| self.is_held(row, field)) {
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

    /// Sets the row's value as `change` says, and how the cell writes it.
    pub fn change_value(&self, row: ObjectId, change: DatabaseValueChange) {
        let Some(format) = change.format else {
            self.set_value(row, change.field_id, change.value);
            return;
        };
        // Only the number of a field of the table's own comes with a format.
        if untrack(|| self.is_held(row, change.field_id)) {
            return;
        }
        if let Some(mut edit) = self.value_edit(row, change.field_id, change.value) {
            let parts = [StylePart::Number(format)];
            edit.0
                .extend(self.style_edit([(row, change.field_id, parts)]).0);
            self.database.operate(edit);
        }
    }

    fn value_edit(&self, row: ObjectId, field: Uuid, value: Option<CellValue>) -> Option<Edit> {
        let held = self
            .database
            .read(|database| database.read::<DatabaseRow>(row))??;
        Some(held.set_cell(row, field, value, self.made()))
    }

    fn set_inverse(&self, inverse: &Inverse, row: ObjectId, value: Option<CellValue>) {
        if let Some(edit) = self.inverse_edit(inverse, row, value) {
            self.editor
                .content_signal::<DatabaseContent>(inverse.source)
                .operate(edit);
        }
    }

    /// The edit of the table whose rows link to this one's that has those of `value` link to `row`.
    /// What is no link has nowhere to be kept, and leaves them as they are.
    fn inverse_edit(
        &self,
        inverse: &Inverse,
        row: ObjectId,
        value: Option<CellValue>,
    ) -> Option<Edit> {
        let database = self.database_id.get_untracked()?;
        let wanted = match value {
            Some(CellValue::Links(links)) => links,
            Some(CellValue::Value(_)) => return None,
            None => Vec::new(),
        };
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
            return None;
        }
        let edit = inverse.edits(target, &wanted, &self.made(), |row| {
            source.read(|rows| rows.read::<DatabaseRow>(row)).ok()?
        });
        (!edit.0.is_empty()).then_some(edit)
    }

    /// Sets the cell, or clears it, as it changes: what comes right after another is undone with it,
    /// as the letters of a word are.
    pub fn set_cell(&self, line: Line, field: Uuid, value: Option<CellValue>) {
        self.change_cells(vec![SetCell::holding(line, field, value)], false);
    }

    /// Sets the cell as `change` says, and how it writes its number.
    pub fn change_cell(&self, line: Line, change: DatabaseValueChange) {
        self.change_cells(vec![self.changed(line, change)], false);
    }

    pub fn pick_value(&self, line: Line, request: DatabaseBlockPickRequest) {
        let data = *self;
        self.editor
            .pick_block(value_block_filter(request), request.anchor, move |picked| {
                let value = DatabaseValue::Block(picked.block_id);
                data.set_cell(line, request.field_id, Some(value.into()));
            });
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

pub fn value_block_filter(request: DatabaseBlockPickRequest) -> BlockFilter {
    BlockFilter {
        block_types: request.block_type.into_iter().collect(),
        ..BlockFilter::default()
    }
}

fn known_inverses(editor: Editor, database: Memo<Option<Uuid>>) -> Memo<Vec<Inverse>> {
    let inverses = watch_inverses(editor, database);
    create_memo(move || inverses.get().unwrap_or_default())
}

/// The names of what the cells of `fields` name: blocks, and rows of other tables.
fn watch_labels(
    editor: Editor,
    database: Memo<Option<Uuid>>,
    fields: Memo<Vec<DatabaseField>>,
) -> Reader<BlockLabels> {
    let targets = create_memo(move || fields.with(|fields| relation_targets(fields)));
    let labels = create_signal(BlockLabels::default());
    watch_row_labels(editor, targets, labels);
    let linked = watch_database_blocks(
        editor,
        database,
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
    Reader::from(labels)
}

/// What `derive` makes of the blocks that `query` of the table finds.
pub fn watch_database_blocks<T: Clone + PartialEq + Default + 'static>(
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
