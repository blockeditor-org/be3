use be_block_model::{
    Anchor, BlockRef, Change, Document, Edit, FieldRef, List, Map, Misread, Model, ObjectId,
};
use be_wasm_schema::{Decode, Encode, Schema, Unknown};
use std::collections::BTreeMap;
use uuid::Uuid;

use crate::database::{CellValue, DatabaseRow, DatabaseValue, RowRef};
use crate::database_schema::DatabaseField;
use be_block_content::{ChildChange, Root};

/// A column as a view names it: a field of its table, or one of a database that links
/// to it, shown the other way round.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum ColumnRef {
    Field(Uuid),
    Inverse(InverseRef),
}

/// `field` of `database`, whose rows link to those of the one it is shown in.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct InverseRef {
    #[schema(with = BlockRef)]
    pub database: Uuid,
    pub field: Uuid,
}

impl ColumnRef {
    pub fn inverse(database: Uuid, field: Uuid) -> Self {
        Self::Inverse(InverseRef { database, field })
    }

    /// The column of `new` where it is one of `old`.
    pub(crate) fn relinked(self, old: Uuid, new: Uuid) -> Option<Self> {
        match self {
            Self::Inverse(InverseRef { database, field }) if database == old => {
                Some(Self::inverse(new, field))
            }
            _ => None,
        }
    }

    /// What the column goes by among the fields shown (`DatabaseField::id`). Of an
    /// inverse it is made up from both ids.
    pub fn id(self) -> Uuid {
        match self {
            Self::Field(field) => field,
            Self::Inverse(InverseRef { database, field }) => Uuid::from_u128(
                database.as_u128().rotate_left(17) ^ field.as_u128() ^ 0x696e_7665_7273_6501,
            ),
        }
    }
}

impl From<Uuid> for ColumnRef {
    fn from(field: Uuid) -> Self {
        Self::Field(field)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum SortDirection {
    #[default]
    #[schema(default)]
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseViewSort {
    /// Always there, unless this build does not read it.
    pub column: Option<ColumnRef>,
    pub direction: SortDirection,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl DatabaseViewSort {
    /// What it sorts by, if this build reads it.
    pub fn read(&self) -> Option<(ColumnRef, SortDirection)> {
        self.column
            .filter(|_| self.misread.is_none())
            .map(|column| (column, self.direction))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum DatabaseViewKind {
    #[default]
    #[schema(default)]
    Spreadsheet,
    Kanban,
    Scatter,
    List,
    Calendar,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FilterCondition {
    #[default]
    #[schema(default)]
    IsSet,
    IsEmpty,
    /// Text that holds one of the filter's `values`, whatever its case.
    Contains,
    /// One of the filter's `values`.
    AnyOf,
    NoneOf,
    IsOpen,
    IsClosed,
}

/// What a filter asks a cell for: that it is a value, or links to a row.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum Wanted {
    Value(DatabaseValue),
    Row(RowRef),
}

impl Wanted {
    /// What it is with `new` in the place of the block `old`, where it names that.
    fn relinked(&self, old: Uuid, new: Uuid) -> Option<Self> {
        match *self {
            Self::Value(DatabaseValue::Block(block)) if block == old => {
                Some(Self::Value(DatabaseValue::Block(new)))
            }
            Self::Row(RowRef { database, row }) if database == old => {
                Some(Self::Row(RowRef { database: new, row }))
            }
            _ => None,
        }
    }

    pub fn is_in(&self, cell: Option<&CellValue>) -> bool {
        match (self, cell) {
            (Self::Value(wanted), Some(CellValue::Value(value))) => wanted == value,
            (Self::Row(wanted), Some(CellValue::Links(links))) => links.contains(wanted),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct FilterValue {
    /// Always there, unless this build does not read it.
    pub wanted: Option<Wanted>,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl From<Wanted> for FilterValue {
    fn from(wanted: Wanted) -> Self {
        Self {
            wanted: Some(wanted),
            misread: None,
        }
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct ViewFilter {
    /// Always there, unless this build does not read it.
    pub column: Option<ColumnRef>,
    pub condition: FilterCondition,
    /// What `AnyOf`, `NoneOf` and `Contains` ask for, kept while another condition is chosen. One
    /// this build does not read has them hide nothing.
    pub values: List<FilterValue>,
    /// Why this build does not read all the filter is, if it does not: it hides nothing then.
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl ViewFilter {
    /// Whether it leaves `row` shown. One of a column that is none of `fields` hides nothing.
    pub fn matches(&self, row: &DatabaseRow, fields: &[DatabaseField]) -> bool {
        let field = self
            .column
            .and_then(|column| fields.iter().find(|field| field.id == column.id()));
        match field.filter(|_| self.misread.is_none()) {
            Some(field) if row.misread(field.id).is_some() => self.matches_unread(),
            Some(field) => self.matches_cell(row.cell(field).as_ref(), field),
            None => true,
        }
    }

    fn matches_cell(&self, cell: Option<&CellValue>, field: &DatabaseField) -> bool {
        let closed = || match cell {
            Some(CellValue::Value(DatabaseValue::Enum(option))) => field.closes(*option),
            _ => false,
        };
        let unread = || self.values.iter().any(|held| held.wanted.is_none());
        let wanted = || self.values.iter().filter_map(|held| held.wanted.as_ref());
        let held = || wanted().any(|wanted| wanted.is_in(cell));
        let contained = || match cell {
            Some(CellValue::Value(DatabaseValue::String(text))) => {
                let text = text.to_lowercase();
                wanted().any(|wanted| match wanted {
                    Wanted::Value(DatabaseValue::String(wanted)) => {
                        text.contains(&wanted.to_lowercase())
                    }
                    _ => false,
                })
            }
            _ => false,
        };
        match self.condition {
            FilterCondition::IsSet => cell.is_some(),
            FilterCondition::IsEmpty => cell.is_none(),
            FilterCondition::AnyOf => unread() || held(),
            FilterCondition::NoneOf => unread() || !held(),
            FilterCondition::IsOpen => !closed(),
            FilterCondition::IsClosed => closed(),
            FilterCondition::Contains => unread() || contained(),
        }
    }

    /// Whether a value this build does not read matches: it is set, and is none this build names.
    fn matches_unread(&self) -> bool {
        matches!(
            self.condition,
            FilterCondition::IsSet | FilterCondition::NoneOf | FilterCondition::IsOpen
        )
    }

    /// The edit that asks for `wanted` alone, and for what only a newer build reads.
    pub fn set_value(&self, filter: ObjectId, wanted: Wanted) -> Edit {
        let held = self.values.iter();
        let mut held = held.filter(|held| held.misread != Some(Misread::Newer));
        let first = match held.next() {
            Some(first) => FilterValue::WANTED.set(first.id, &Some(wanted)),
            None => return Self::add_value(filter, wanted),
        };
        let others = held.map(|held| Change::remove(held.id));
        others.chain([first]).collect()
    }

    pub fn add_value(filter: ObjectId, wanted: Wanted) -> Edit {
        Self::VALUES
            .insert(filter, Anchor::End, &wanted.into())
            .1
            .into()
    }

    pub fn remove_value(&self, wanted: &Wanted) -> Edit {
        let held = self
            .values
            .iter()
            .filter(|held| held.wanted.as_ref() == Some(wanted));
        held.map(|held| Change::remove(held.id)).collect()
    }
}

/// What a view's map has set of one column (`DatabaseView::of_columns`).
pub trait SetOfColumn: Clone {
    fn column(&self) -> ColumnRef;

    /// The same, set of `column`.
    fn set_of(self, column: ColumnRef) -> Self;
}

impl SetOfColumn for ColumnRef {
    fn column(&self) -> ColumnRef {
        *self
    }

    fn set_of(self, column: ColumnRef) -> Self {
        column
    }
}

impl SetOfColumn for ColumnWidth {
    fn column(&self) -> ColumnRef {
        self.column
    }

    fn set_of(self, column: ColumnRef) -> Self {
        Self { column, ..self }
    }
}

impl SetOfColumn for ColumnTotal {
    fn column(&self) -> ColumnRef {
        self.column
    }

    fn set_of(self, column: ColumnRef) -> Self {
        Self { column, ..self }
    }
}

/// What stands below a column, worked out over the rows the view shows.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ColumnTotal {
    pub column: ColumnRef,
    /// The name of the function that makes one of them all, as a formula has it (`SUM`).
    pub function: String,
    #[schema(unknown)]
    pub rest: Unknown,
}

/// How wide a column was drawn to be.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ColumnWidth {
    pub column: ColumnRef,
    /// In logical pixels.
    pub width: f64,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseView {
    /// The table shown, none for the view a table has of its own (`Database::view`).
    pub database: Option<BlockRef>,
    /// What the rows are sorted by: the first, then the next where that has them alike.
    pub sorts: List<DatabaseViewSort>,
    pub kind: DatabaseViewKind,
    pub group_by: Option<ColumnRef>,
    pub scatter_x: Option<ColumnRef>,
    pub scatter_y: Option<ColumnRef>,
    pub filters: List<ViewFilter>,
    /// The columns not shown, whichever kind the view is of: each shows the title all the same.
    ///
    /// This, `widths` and `totals` are what was set of a column, a map for each setting. A key is the
    /// `ColumnRef::id` the column had as it was set, for two people who set one thing to set it
    /// once, and a copy with new ids keeps the old one's. So a column is found by the value, and
    /// may have two entries once it was set in the copy: the one under the id it has now holds,
    /// and whoever sets it removes the others (`of_columns`, `set_of_column`).
    pub hidden: Map<Uuid, ColumnRef>,
    /// A column not in it is as wide as its type says.
    pub widths: Map<Uuid, ColumnWidth>,
    /// A column not in it has nothing below it, and with none in it there is no row of totals.
    pub totals: Map<Uuid, ColumnTotal>,
    /// Whether a list shows the groups that no row is in. A board shows every column, for a row to
    /// be moved to.
    pub list_shows_empty_groups: bool,
    pub calendar_start: Option<ColumnRef>,
    pub calendar_end: Option<ColumnRef>,
}

impl DatabaseView {
    pub fn of(database: Uuid) -> Self {
        Self {
            database: Some(BlockRef(database)),
            ..Self::default()
        }
    }

    pub fn set_database(database: Uuid) -> Edit {
        Self::DATABASE
            .set(ObjectId::ROOT, &Some(BlockRef(database)))
            .into()
    }

    /// The edit that has the view sort by `sort` first. Where that is the column it does already,
    /// what it sorts by next stays; else that goes, but for what only a newer build reads.
    pub fn set_sort(&self, view: ObjectId, sort: Option<(ColumnRef, SortDirection)>) -> Edit {
        let first = self.sorts.iter().find(|held| held.read().is_some());
        if let (Some(first), Some((column, direction))) = (first, sort)
            && first.column == Some(column)
        {
            return DatabaseViewSort::DIRECTION.set(first.id, &direction).into();
        }
        let held = self.sorts.iter();
        let held = held.filter(|held| held.misread != Some(Misread::Newer));
        let chosen = sort.map(|(column, direction)| DatabaseViewSort {
            column: Some(column),
            direction,
            misread: None,
        });
        let chosen = chosen.map(|sort| Self::SORTS.insert(view, Anchor::End, &sort).1);
        held.map(|held| Change::remove(held.id))
            .chain(chosen)
            .collect()
    }

    pub fn set_kind(view: ObjectId, kind: DatabaseViewKind) -> Edit {
        Self::KIND.set(view, &kind).into()
    }

    pub fn set_group_by(view: ObjectId, column: Option<ColumnRef>) -> Edit {
        Self::GROUP_BY.set(view, &column).into()
    }

    /// What the map `held` has set of each column, by the id the column goes by now.
    pub fn of_columns<V: SetOfColumn>(held: &Map<Uuid, V>) -> BTreeMap<Uuid, &V> {
        let mut found = BTreeMap::new();
        for (key, set) in held.iter() {
            let column = set.column().id();
            if *key == column || !found.contains_key(&column) {
                found.insert(column, set);
            }
        }
        found
    }

    /// The edit that has the map `field` of the view at `view`, which holds `held`, set `set` of
    /// `column`, or nothing for none.
    fn set_of_column<V>(
        field: FieldRef<Self, Map<Uuid, V>>,
        held: &Map<Uuid, V>,
        view: ObjectId,
        column: ColumnRef,
        set: Option<&V>,
    ) -> Edit
    where
        V: SetOfColumn + Encode + for<'a> Decode<'a>,
    {
        let own = column.id();
        let others = held.iter();
        let others =
            others.filter(|(key, held)| held.column() == column && (set.is_none() || **key != own));
        others
            .map(|(key, _)| field.put(view, key, None))
            .chain(set.map(|set| field.put(view, &own, Some(set))))
            .collect()
    }

    pub fn set_hidden(&self, view: ObjectId, column: ColumnRef, hidden: bool) -> Edit {
        let set = hidden.then_some(&column);
        Self::set_of_column(Self::HIDDEN, &self.hidden, view, column, set)
    }

    /// Has the column as wide as this, in logical pixels.
    pub fn set_width(&self, view: ObjectId, column: ColumnRef, width: f64) -> Edit {
        let set = ColumnWidth {
            column,
            width,
            rest: Unknown::default(),
        };
        Self::set_of_column(Self::WIDTHS, &self.widths, view, column, Some(&set))
    }

    /// Has what `function` makes of the column below it, or nothing.
    pub fn set_total(&self, view: ObjectId, column: ColumnRef, function: Option<&str>) -> Edit {
        let set = function.map(|function| ColumnTotal {
            column,
            function: function.to_owned(),
            rest: Unknown::default(),
        });
        Self::set_of_column(Self::TOTALS, &self.totals, view, column, set.as_ref())
    }

    pub fn set_list_shows_empty_groups(view: ObjectId, shown: bool) -> Edit {
        Self::LIST_SHOWS_EMPTY_GROUPS.set(view, &shown).into()
    }

    pub fn set_scatter_x(view: ObjectId, column: Option<ColumnRef>) -> Edit {
        Self::SCATTER_X.set(view, &column).into()
    }

    pub fn set_scatter_y(view: ObjectId, column: Option<ColumnRef>) -> Edit {
        Self::SCATTER_Y.set(view, &column).into()
    }

    pub fn set_calendar_start(view: ObjectId, column: Option<ColumnRef>) -> Edit {
        Self::CALENDAR_START.set(view, &column).into()
    }

    pub fn set_calendar_end(view: ObjectId, column: Option<ColumnRef>) -> Edit {
        Self::CALENDAR_END.set(view, &column).into()
    }

    pub fn shows(&self, row: &DatabaseRow, fields: &[DatabaseField]) -> bool {
        self.filters
            .iter()
            .all(|filter| filter.matches(row, fields))
    }

    pub fn add_filter(
        view: ObjectId,
        column: ColumnRef,
        condition: FilterCondition,
        values: impl IntoIterator<Item = Wanted>,
    ) -> (ObjectId, Edit) {
        let filter = ViewFilter {
            column: Some(column),
            condition,
            values: values.into_iter().map(FilterValue::from).collect(),
            misread: None,
        };
        let (id, change) = Self::FILTERS.insert(view, Anchor::End, &filter);
        (id, change.into())
    }

    pub fn set_filter_condition(filter: ObjectId, condition: FilterCondition) -> Edit {
        ViewFilter::CONDITION.set(filter, &condition).into()
    }

    pub fn remove_filter(filter: ObjectId) -> Edit {
        Change::remove(filter).into()
    }

    /// As `relinked`, of one of its maps.
    fn relink_columns<V>(
        field: FieldRef<Self, Map<Uuid, V>>,
        held: &Map<Uuid, V>,
        at: ObjectId,
        old: Uuid,
        new: Uuid,
    ) -> Edit
    where
        V: SetOfColumn + Encode + for<'a> Decode<'a>,
    {
        let mut edit = Edit::default();
        for set in Self::of_columns(held).into_values() {
            if let Some(column) = set.column().relinked(old, new) {
                let moved = set.clone().set_of(column);
                let gone = Self::set_of_column(field, held, at, set.column(), None);
                edit.0.extend(gone.0);
                edit.0
                    .extend(Self::set_of_column(field, held, at, column, Some(&moved)).0);
            }
        }
        edit
    }

    /// The edit that has the view at `at` name the block `new` where it names `old`. The table's
    /// own view goes with its cells, so it asks for the rows they link to now.
    pub(crate) fn relinked(&self, at: ObjectId, old: Uuid, new: Uuid) -> Edit {
        let mut edit = Edit::default();
        for (field, column) in [
            (Self::GROUP_BY, self.group_by),
            (Self::SCATTER_X, self.scatter_x),
            (Self::SCATTER_Y, self.scatter_y),
            (Self::CALENDAR_START, self.calendar_start),
            (Self::CALENDAR_END, self.calendar_end),
        ] {
            if let Some(column) = column.and_then(|column| column.relinked(old, new)) {
                edit.0.push(field.set(at, &Some(column)));
            }
        }
        for sort in self.sorts.iter() {
            if let Some(column) = sort.column.and_then(|column| column.relinked(old, new)) {
                edit.0
                    .push(DatabaseViewSort::COLUMN.set(sort.id, &Some(column)));
            }
        }
        edit.0
            .extend(Self::relink_columns(Self::HIDDEN, &self.hidden, at, old, new).0);
        edit.0
            .extend(Self::relink_columns(Self::WIDTHS, &self.widths, at, old, new).0);
        edit.0
            .extend(Self::relink_columns(Self::TOTALS, &self.totals, at, old, new).0);
        let relinks_cells = self
            .database
            .is_none_or(|database| database == BlockRef(old));
        for filter in self.filters.iter() {
            let column = filter.column.and_then(|column| column.relinked(old, new));
            if column.is_some() {
                edit.0.push(ViewFilter::COLUMN.set(filter.id, &column));
            }
            // Its cells name the original still, unless they are the copy's.
            if !relinks_cells && column.is_none() {
                continue;
            }
            for held in filter.values.iter() {
                let wanted = held.wanted.as_ref();
                if let Some(wanted) = wanted.and_then(|wanted| wanted.relinked(old, new)) {
                    edit.0.push(FilterValue::WANTED.set(held.id, &Some(wanted)));
                }
            }
        }
        edit
    }
}

impl Root for DatabaseView {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x0000_6461_7461_6261_7365_2d76_6965_7701);

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let ChildChange::Replace { old, new } = change else {
            return None;
        };
        let view = document.root();
        let mut edit = view.relinked(ObjectId::ROOT, old, new);
        if view.database == Some(BlockRef(old)) {
            edit.0.extend(Self::set_database(new).0);
        }
        (!edit.0.is_empty()).then_some(edit)
    }
}

pub type DatabaseViewContent = Document<DatabaseView>;
