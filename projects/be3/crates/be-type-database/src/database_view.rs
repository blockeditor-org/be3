use be_block_model::{
    Anchor, BlockRef, Change, Document, Edit, List, Map, Misread, Model, ObjectId,
};
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::database::{DatabaseRow, DatabaseValue};
use crate::database_schema::DatabaseField;
use be_block_content::Root;

/// A column as a view names it: a field of its database's schema, or, shown the other way round,
/// a field of `inverse_in`, another database whose rows link to this one's.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct ColumnRef {
    pub field: Uuid,
    #[schema(with = Option<BlockRef>)]
    pub inverse_in: Option<Uuid>,
}

impl ColumnRef {
    pub fn inverse(database: Uuid, field: Uuid) -> Self {
        Self {
            field,
            inverse_in: Some(database),
        }
    }

    /// What the column goes by among the fields shown (`DatabaseField::id`). Never stored: of an
    /// inverse it is made up from both ids.
    pub fn id(self) -> Uuid {
        let field = self.field.as_u128();
        self.inverse_in.map_or(self.field, |database| {
            Uuid::from_u128(database.as_u128().rotate_left(17) ^ field ^ 0x696e_7665_7273_6501)
        })
    }
}

impl From<Uuid> for ColumnRef {
    fn from(field: Uuid) -> Self {
        Self {
            field,
            inverse_in: None,
        }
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
    pub column: ColumnRef,
    pub direction: SortDirection,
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

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FilterCondition {
    #[default]
    #[schema(default)]
    IsSet,
    IsEmpty,
    Contains(String),
    /// Of the filter's `values`.
    AnyOf,
    NoneOf,
    IsOpen,
    IsClosed,
}

/// Whether a cell holding `value` is the wanted one, or has a link to it among its links.
pub fn holds(value: Option<&DatabaseValue>, wanted: &DatabaseValue) -> bool {
    match (value, wanted) {
        (Some(DatabaseValue::Links(targets)), DatabaseValue::Relation(target)) => {
            targets.contains(target)
        }
        (value, wanted) => value == Some(wanted),
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct FilterValue {
    /// Always there, unless this build does not read it.
    pub wanted: Option<DatabaseValue>,
}

impl From<DatabaseValue> for FilterValue {
    fn from(value: DatabaseValue) -> Self {
        Self {
            wanted: Some(value),
        }
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct ViewFilter {
    pub column: Option<ColumnRef>,
    pub condition: FilterCondition,
    /// What `AnyOf` and `NoneOf` ask for, kept while another condition is chosen. One this build
    /// does not read has them hide nothing.
    pub values: List<FilterValue>,
    /// Why this build does not read all the filter is, if it does not: it hides nothing then.
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl ViewFilter {
    pub fn matches(&self, row: &DatabaseRow, fields: &[DatabaseField]) -> bool {
        self.misread.is_some()
            || self.column.is_none_or(|column| {
                let field = column.id();
                let schema = fields.iter().find(|known| known.id == field);
                match row.misread(field) {
                    Some(_) => self.matches_unread(),
                    None => self.matches_value(row.get(field).as_ref(), schema),
                }
            })
    }

    fn matches_value(&self, value: Option<&DatabaseValue>, field: Option<&DatabaseField>) -> bool {
        let closed = || match value {
            Some(DatabaseValue::Enum(option)) => field.is_some_and(|field| field.closes(*option)),
            _ => false,
        };
        let unread = || self.values.iter().any(|held| held.wanted.is_none());
        let held = || {
            let mut wanted = self.values.iter().filter_map(|held| held.wanted.as_ref());
            wanted.any(|wanted| holds(value, wanted))
        };
        match &self.condition {
            FilterCondition::IsSet => value.is_some(),
            FilterCondition::IsEmpty => value.is_none(),
            FilterCondition::AnyOf => unread() || held(),
            FilterCondition::NoneOf => unread() || !held(),
            FilterCondition::IsOpen => !closed(),
            FilterCondition::IsClosed => closed(),
            FilterCondition::Contains(needle) => match value {
                Some(DatabaseValue::String(text)) => {
                    text.to_lowercase().contains(&needle.to_lowercase())
                }
                _ => false,
            },
        }
    }

    /// Whether a value this build does not read matches: it is set, and is none this build names.
    fn matches_unread(&self) -> bool {
        matches!(
            self.condition,
            FilterCondition::IsSet | FilterCondition::NoneOf | FilterCondition::IsOpen
        )
    }

    /// The edit that asks for `value` alone.
    pub fn set_value(&self, filter: ObjectId, value: DatabaseValue) -> Edit {
        let mut held = self.values.iter().map(|held| held.id);
        let first = match held.next() {
            Some(first) => FilterValue::WANTED.set(first, &Some(value)),
            None => return Self::add_value(filter, value),
        };
        held.map(Change::remove).chain([first]).collect()
    }

    pub fn add_value(filter: ObjectId, value: DatabaseValue) -> Edit {
        Self::VALUES
            .insert(filter, Anchor::End, &value.into())
            .1
            .into()
    }

    pub fn remove_value(&self, value: &DatabaseValue) -> Edit {
        let held = self
            .values
            .iter()
            .filter(|held| held.wanted.as_ref() == Some(value));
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
    pub hidden: Map<ColumnRef, bool>,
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

    /// The edit that has `view` sort by `sort` alone, or by nothing.
    pub fn set_sort(view: &DatabaseViewContent, sort: Option<DatabaseViewSort>) -> Edit {
        let mut held = view.ids(ObjectId::ROOT, Self::SORTS).into_iter();
        let first = sort.map(|sort| match held.next() {
            Some(first) => vec![
                DatabaseViewSort::COLUMN.set(first, &sort.column),
                DatabaseViewSort::DIRECTION.set(first, &sort.direction),
            ],
            None => vec![Self::SORTS.insert(ObjectId::ROOT, Anchor::End, &sort).1],
        });
        let gone = held.map(Change::remove);
        gone.chain(first.into_iter().flatten()).collect()
    }

    pub fn set_kind(kind: DatabaseViewKind) -> Edit {
        Self::KIND.set(ObjectId::ROOT, &kind).into()
    }

    pub fn set_group_by(column: Option<ColumnRef>) -> Edit {
        Self::GROUP_BY.set(ObjectId::ROOT, &column).into()
    }

    pub fn set_hidden(column: ColumnRef, hidden: bool) -> Edit {
        let hidden = hidden.then_some(&true);
        Self::HIDDEN.put(ObjectId::ROOT, &column, hidden).into()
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
        column: Option<ColumnRef>,
        condition: FilterCondition,
        values: impl IntoIterator<Item = DatabaseValue>,
    ) -> (ObjectId, Edit) {
        let filter = ViewFilter {
            column,
            condition,
            values: values.into_iter().map(FilterValue::from).collect(),
            misread: None,
        };
        let (id, change) = Self::FILTERS.insert(ObjectId::ROOT, Anchor::End, &filter);
        (id, change.into())
    }

    pub fn set_filter_condition(filter: ObjectId, condition: &FilterCondition) -> Edit {
        ViewFilter::CONDITION.set(filter, condition).into()
    }

    pub fn remove_filter(filter: ObjectId) -> Edit {
        Change::remove(filter).into()
    }
}

impl Root for DatabaseView {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x0000_6461_7461_6261_7365_2d76_6965_7701);
}

pub type DatabaseViewContent = Document<DatabaseView>;
