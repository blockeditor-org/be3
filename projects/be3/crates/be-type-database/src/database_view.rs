use be_block_model::{
    Anchor, BlockRef, Change, Document, Edit, List, Map, Misread, Model, ObjectId,
};
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::database::{CellValue, DatabaseRow, DatabaseValue, RowRef};
use crate::database_schema::DatabaseField;
use be_block_content::{ChildChange, Root};

/// A column as a view names it: a field of its database's schema, or one of a database that links
/// to it, shown the other way round.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum ColumnRef {
    Field(Uuid),
    Inverse(InverseRef),
}

/// `field` of `database`, whose rows link to those of the one it is shown in.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct InverseRef {
    #[schema(with = BlockRef)]
    pub database: Uuid,
    pub field: Uuid,
}

impl ColumnRef {
    pub fn inverse(database: Uuid, field: Uuid) -> Self {
        Self::Inverse(InverseRef { database, field })
    }

    /// The column now that the database `old` is `new`, or none if that is gone, where it is of it.
    fn relinked(self, old: Uuid, new: Option<Uuid>) -> Option<Option<Self>> {
        match self {
            Self::Inverse(held) if held.database == old => {
                Some(new.map(|database| Self::inverse(database, held.field)))
            }
            _ => None,
        }
    }

    /// What the column goes by among the fields shown (`DatabaseField::id`), and what a
    /// view holds it hidden by. Of an inverse it is made up from both ids.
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
    /// What it is now that the block `old` is `new`, or none if that is gone, where it names it.
    fn relinked(&self, old: Uuid, new: Option<Uuid>) -> Option<Option<Self>> {
        match self {
            Self::Value(DatabaseValue::Block(block)) if *block == old => {
                Some(new.map(|block| Self::Value(DatabaseValue::Block(block))))
            }
            Self::Row(link) if link.database == old => Some(new.map(|database| {
                Self::Row(RowRef {
                    database,
                    row: link.row,
                })
            })),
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
    /// The changes that have it name the block `new` for `old`. Where that is gone and leaves it
    /// no column or nothing to ask for, it goes too.
    fn relinked(&self, filter: ObjectId, old: Uuid, new: Option<Uuid>) -> Vec<Change> {
        let column = self.column.and_then(|column| column.relinked(old, new));
        let values = self.values.iter();
        let values = values.filter_map(|held| {
            let wanted = held.wanted.as_ref()?.relinked(old, new)?;
            Some((held.id, wanted))
        });
        let values: Vec<(ObjectId, Option<Wanted>)> = values.collect();
        let emptied = values.len() == self.values.len()
            && !values.is_empty()
            && values.iter().all(|(_, wanted)| wanted.is_none());
        if emptied || column == Some(None) {
            return vec![Change::remove(filter)];
        }
        let column = column.map(|column| Self::COLUMN.set(filter, &column));
        let values = values.into_iter().map(|(id, wanted)| match wanted {
            Some(_) => FilterValue::WANTED.set(id, &wanted),
            None => Change::remove(id),
        });
        column.into_iter().chain(values).collect()
    }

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

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseView {
    pub database: Option<BlockRef>,
    /// What the rows are sorted by: the first, then the next where that has them alike.
    pub sorts: List<DatabaseViewSort>,
    pub kind: DatabaseViewKind,
    pub group_by: Option<ColumnRef>,
    pub scatter_x: Option<ColumnRef>,
    pub scatter_y: Option<ColumnRef>,
    pub filters: List<ViewFilter>,
    /// By `ColumnRef::id`, as a key is of no type that grows.
    pub hidden: Map<Uuid, ColumnRef>,
    pub show_empty_groups: bool,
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
    pub fn set_sort(&self, sort: Option<(ColumnRef, SortDirection)>) -> Edit {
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
        let chosen = chosen.map(|sort| Self::SORTS.insert(ObjectId::ROOT, Anchor::End, &sort).1);
        held.map(|held| Change::remove(held.id))
            .chain(chosen)
            .collect()
    }

    pub fn set_kind(kind: DatabaseViewKind) -> Edit {
        Self::KIND.set(ObjectId::ROOT, &kind).into()
    }

    pub fn set_group_by(column: Option<ColumnRef>) -> Edit {
        Self::GROUP_BY.set(ObjectId::ROOT, &column).into()
    }

    pub fn set_hidden(column: ColumnRef, hidden: bool) -> Edit {
        let hidden = hidden.then_some(&column);
        Self::HIDDEN
            .put(ObjectId::ROOT, &column.id(), hidden)
            .into()
    }

    pub fn set_show_empty_groups(shown: bool) -> Edit {
        Self::SHOW_EMPTY_GROUPS.set(ObjectId::ROOT, &shown).into()
    }

    pub fn set_scatter_x(column: Option<ColumnRef>) -> Edit {
        Self::SCATTER_X.set(ObjectId::ROOT, &column).into()
    }

    pub fn set_scatter_y(column: Option<ColumnRef>) -> Edit {
        Self::SCATTER_Y.set(ObjectId::ROOT, &column).into()
    }

    pub fn set_calendar_start(column: Option<ColumnRef>) -> Edit {
        Self::CALENDAR_START.set(ObjectId::ROOT, &column).into()
    }

    pub fn set_calendar_end(column: Option<ColumnRef>) -> Edit {
        Self::CALENDAR_END.set(ObjectId::ROOT, &column).into()
    }

    pub fn shows(&self, row: &DatabaseRow, fields: &[DatabaseField]) -> bool {
        self.filters
            .iter()
            .all(|filter| filter.matches(row, fields))
    }

    pub fn add_filter(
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
        let (id, change) = Self::FILTERS.insert(ObjectId::ROOT, Anchor::End, &filter);
        (id, change.into())
    }

    pub fn set_filter_condition(filter: ObjectId, condition: FilterCondition) -> Edit {
        ViewFilter::CONDITION.set(filter, &condition).into()
    }

    pub fn remove_filter(filter: ObjectId) -> Edit {
        Change::remove(filter).into()
    }
}

impl Root for DatabaseView {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x0000_6461_7461_6261_7365_2d76_6965_7701);

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let (old, new) = change.replacing()?;
        let view = document.root();
        let mut changes = Vec::new();
        if view.database == Some(BlockRef(old)) {
            changes.push(Self::DATABASE.set(ObjectId::ROOT, &new.map(BlockRef)));
        }
        for (field, column) in [
            (Self::GROUP_BY, view.group_by),
            (Self::SCATTER_X, view.scatter_x),
            (Self::SCATTER_Y, view.scatter_y),
            (Self::CALENDAR_START, view.calendar_start),
            (Self::CALENDAR_END, view.calendar_end),
        ] {
            let column = column.and_then(|column| column.relinked(old, new));
            changes.extend(column.map(|column| field.set(ObjectId::ROOT, &column)));
        }
        for sort in view.sorts.iter() {
            match sort.column.and_then(|column| column.relinked(old, new)) {
                Some(None) => changes.push(Change::remove(sort.id)),
                Some(column) => changes.push(DatabaseViewSort::COLUMN.set(sort.id, &column)),
                None => {}
            }
        }
        for (key, column) in view.hidden.iter() {
            if let Some(column) = column.relinked(old, new) {
                changes.push(Self::HIDDEN.put(ObjectId::ROOT, key, None));
                changes.extend(
                    column.map(|column| {
                        Self::HIDDEN.put(ObjectId::ROOT, &column.id(), Some(&column))
                    }),
                );
            }
        }
        for filter in view.filters.iter() {
            changes.extend(filter.relinked(filter.id, old, new));
        }
        Some(Edit(changes))
    }
}

pub type DatabaseViewContent = Document<DatabaseView>;
