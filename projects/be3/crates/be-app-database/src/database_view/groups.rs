use be_sdk_beui::be_block_content::ObjectId;
use be_type_database::database::{DatabaseRow, DatabaseValue, RowRef, short_id};
use be_type_database::database_schema::{DatabaseEnumOption, DatabaseField, DatabaseFieldType};
use be_type_database::database_view::{SortDirection, ViewFilter};
use uuid::Uuid;

use crate::database_view::sort::{BlockLabels, SortPlace, SortValue, sort_place};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GroupKey {
    All,
    Empty,
    Option(Uuid),
    Row(RowRef),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: GroupKey,
    pub label: String,
    pub option: Option<DatabaseEnumOption>,
    pub closed: bool,
    pub rows: Vec<ObjectId>,
}

impl Group {
    pub fn value(&self) -> Option<DatabaseValue> {
        match self.key {
            GroupKey::Option(option) => Some(DatabaseValue::Enum(option)),
            GroupKey::Row(row) => Some(DatabaseValue::Relation(row)),
            GroupKey::All | GroupKey::Empty => None,
        }
    }
}

pub fn groupable(field: &DatabaseField) -> bool {
    match field.field_type {
        DatabaseFieldType::Enum => true,
        DatabaseFieldType::Relation => !field.relation_options.multiple,
        _ => false,
    }
}

#[cfg(test)]
thread_local! {
    /// How many times a row's place was worked out: what an edit costs a view.
    pub static PLACED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What decides which rows a view shows, and in what order.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    pub fields: Vec<DatabaseField>,
    pub filters: Vec<ViewFilter>,
    pub sort: Option<(SortDirection, DatabaseField)>,
    pub group: Option<DatabaseField>,
    pub search: String,
    pub title: Option<Uuid>,
    pub prefix: String,
    /// Whether it reads a field that rows of another database fill in.
    pub reads_inverses: bool,
}

/// Where a view has a row: those it hides last, then by group and sort. Rows in one place are in
/// the database's order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub hidden: bool,
    pub group: GroupPlace,
    pub sort: SortPlace,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupPlace {
    Option(usize),
    Row(String, RowRef),
    Rest,
}

impl Arrangement {
    pub fn reads_labels(&self) -> bool {
        let sorted = self.sort.iter().map(|(_, field)| field);
        sorted.chain(&self.group).any(|field| {
            matches!(
                field.field_type,
                DatabaseFieldType::Block | DatabaseFieldType::Relation
            )
        })
    }

    pub fn place(&self, id: ObjectId, row: &DatabaseRow, labels: &BlockLabels) -> Place {
        #[cfg(test)]
        PLACED.set(PLACED.get() + 1);
        let code = || short_id(&self.prefix, id.as_uuid());
        let hidden = !self
            .filters
            .iter()
            .all(|filter| filter.matches(row, &self.fields))
            || !matches_search(row, self.title, code, &self.search);
        let sort = self.sort.as_ref().filter(|_| !hidden);
        let group = self.group.as_ref().filter(|_| !hidden);
        Place {
            hidden,
            group: group.map_or(GroupPlace::Rest, |field| group_place(row, field, labels)),
            sort: sort.map_or(
                SortPlace::Ascending(SortValue::None),
                |(direction, field)| sort_place(row, *direction, field, labels),
            ),
        }
    }

    /// The groups of the rows in `order`, which is by `place`. It reads only the rows about where
    /// one group ends and the next begins: a row that changes group moves, or was the last of the
    /// one or the first of the other.
    pub fn groups(
        &self,
        order: &[ObjectId],
        place: impl Fn(ObjectId) -> Option<Place>,
        labels: &BlockLabels,
        show_empty: bool,
    ) -> Vec<Group> {
        let mut found: Vec<(GroupPlace, Vec<ObjectId>)> = Vec::new();
        let mut rest = order;
        while let Some(first) = rest.first().and_then(|id| place(*id)) {
            if first.hidden {
                break;
            }
            let (rows, after) = rest.split_at(rest.partition_point(|id| {
                place(*id).is_some_and(|place| !place.hidden && place.group == first.group)
            }));
            found.push((first.group, rows.to_vec()));
            rest = after;
        }
        let Some(field) = &self.group else {
            return vec![Group {
                key: GroupKey::All,
                label: String::new(),
                option: None,
                closed: false,
                rows: found.pop().map(|(_, rows)| rows).unwrap_or_default(),
            }];
        };
        if show_empty {
            let every: Vec<GroupPlace> = match (field.field_type, field.relation_options.database) {
                (DatabaseFieldType::Enum, _) => (0..field.enum_options.len())
                    .map(GroupPlace::Option)
                    .collect(),
                (_, Some(database)) => (labels.rows_of(database).into_iter())
                    .map(|(link, label)| GroupPlace::Row(label.to_lowercase(), link))
                    .collect(),
                _ => Vec::new(),
            };
            for place in every {
                if let Err(at) = found.binary_search_by(|(held, _)| held.cmp(&place)) {
                    found.insert(at, (place, Vec::new()));
                }
            }
        }
        found
            .into_iter()
            .map(|(place, rows)| {
                let option = match place {
                    GroupPlace::Option(at) => field.enum_options.get(at).cloned(),
                    _ => None,
                };
                let (key, label) = match (place, &option) {
                    (GroupPlace::Row(_, link), _) => (GroupKey::Row(link), labels.row(&link)),
                    (_, Some(option)) => (GroupKey::Option(option.id), option.name.clone()),
                    _ => (GroupKey::Empty, format!("No {}", field.name.to_lowercase())),
                };
                Group {
                    key,
                    label,
                    closed: option.as_ref().is_some_and(|option| option.closed),
                    option,
                    rows,
                }
            })
            .collect()
    }
}

fn group_place(row: &DatabaseRow, field: &DatabaseField, labels: &BlockLabels) -> GroupPlace {
    let link = match row.get(field.id) {
        Some(DatabaseValue::Enum(id)) => {
            let place = field.enum_options.iter().position(|held| held.id == id);
            return place.map_or(GroupPlace::Rest, GroupPlace::Option);
        }
        Some(DatabaseValue::Relation(link)) => link,
        Some(DatabaseValue::Links(links)) if links.len() == 1 => links[0],
        _ => return GroupPlace::Rest,
    };
    GroupPlace::Row(labels.row(&link).to_lowercase(), link)
}

pub fn matches_search(
    row: &DatabaseRow,
    title: Option<Uuid>,
    code: impl Fn() -> String,
    query: &str,
) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let titled = title.and_then(|field| match row.value(field) {
        Some(DatabaseValue::String(text)) => Some(text.to_lowercase()),
        _ => None,
    });
    titled.is_some_and(|text| text.contains(&query)) || code().to_lowercase().contains(&query)
}
