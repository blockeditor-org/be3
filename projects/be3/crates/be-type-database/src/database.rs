use std::collections::BTreeMap;

use be_block_model::{
    Anchor, BlockRef, Change, Document, Edit, FieldRef, List, Map, Misread, Model, ObjectId,
};
use be_wasm_schema::{Encode, Schema, Unknown};
use uuid::Uuid;

use be_block_content::{ChildChange, Root, unread};

use crate::database_schema::{
    ChoiceColor, DatabaseField, DatabaseFieldType, DatabaseRelationOptions, HoldsFields,
    SchemaField, read_fields, title_field,
};
use crate::database_view::{ColumnRef, DatabaseView};
use crate::formula::Formula;
use crate::style::{CellAlign, CellStyle, NumberFormat, StylePart};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(
    unfrozen,
    drops_unknown = "another way to say a color is another kind of value"
)]
pub struct DatabaseColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct RowRef {
    #[schema(with = BlockRef)]
    pub database: Uuid,
    pub row: Uuid,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum DatabaseValue {
    String(String),
    Number(f64),
    Enum(Uuid),
    Block(#[schema(with = BlockRef)] Uuid),
    Boolean(bool),
    Color(DatabaseColor),
    /// The days since 1970-01-01.
    Date(i64),
    /// The minutes since 1970-01-01 00:00 as the clock showed them where it was typed: it has no
    /// time zone, and reads the same in any.
    LocalDateTime(i64),
    /// What the cell is worked out from, before its field's.
    Formula(Formula),
}

impl DatabaseValue {
    /// The minutes since 1970-01-01 00:00 of a date or a time, a date's as its day begins.
    pub fn minutes(&self) -> Option<i64> {
        match self {
            Self::Date(days) => Some(days.saturating_mul(24 * 60)),
            Self::LocalDateTime(minutes) => Some(*minutes),
            _ => None,
        }
    }
}

/// What a cell holds: a value, or the rows a relation links to, which are stored beside the values
/// (`Links`).
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum CellValue {
    Value(DatabaseValue),
    Links(Vec<RowRef>),
}

impl From<DatabaseValue> for CellValue {
    fn from(value: DatabaseValue) -> Self {
        Self::Value(value)
    }
}

impl CellValue {
    pub fn links(self) -> Vec<RowRef> {
        match self {
            Self::Value(_) => Vec::new(),
            Self::Links(links) => links,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct RowLink {
    pub field: Uuid,
    pub target: RowRef,
}

/// What a link holds besides what it links. A key gains no field, so whatever a link gains is here.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Linked {
    #[schema(unknown)]
    pub rest: Unknown,
}

/// The rows the relations of a row, or of a canvas's component, link to. A relation that holds one
/// shows the first, as two people may each set it at once, and drops the rest as it is set again.
pub type Links = Map<RowLink, Linked>;

/// The fields with a link this build does not read, and why (`Map::misread`).
pub fn unread_links(links: &Links) -> impl Iterator<Item = (Uuid, Misread)> {
    links.unread().map(|(link, misread)| (link.field, misread))
}

/// Cells as they are stored.
pub fn stored(
    cells: impl IntoIterator<Item = (Uuid, CellValue)>,
) -> (Map<Uuid, DatabaseValue>, Links) {
    let (mut values, mut links) = (Vec::new(), Vec::new());
    for (field, cell) in cells {
        match cell {
            CellValue::Value(value) => values.push((field, value)),
            CellValue::Links(targets) => links.extend(
                (targets.into_iter()).map(|target| (RowLink { field, target }, Linked::default())),
            ),
        }
    }
    (values.into_iter().collect(), links.into_iter().collect())
}

/// Cells from how they are stored.
pub fn cells_of(values: &Map<Uuid, DatabaseValue>, links: &Links) -> BTreeMap<Uuid, CellValue> {
    let values = values.iter();
    let mut cells: BTreeMap<Uuid, CellValue> = values
        .map(|(field, value)| (*field, CellValue::Value(value.clone())))
        .collect();
    for (link, _) in links.iter() {
        match cells.get_mut(&link.field) {
            Some(CellValue::Links(targets)) => targets.push(link.target),
            _ => {
                cells.insert(link.field, CellValue::Links(vec![link.target]));
            }
        }
    }
    cells
}

/// What each link into the database `old` is, now that it is `new`, or gone.
pub fn relinked(
    links: &Links,
    old: Uuid,
    new: Option<Uuid>,
) -> impl Iterator<Item = (RowLink, Option<Linked>)> {
    let links = links.iter();
    let links = links.filter(move |(link, _)| link.target.database == old);
    links.flat_map(move |(link, linked)| {
        let moved = new.map(|database| {
            let mut link = *link;
            link.target.database = database;
            (link, Some(linked.clone()))
        });
        std::iter::once((*link, None)).chain(moved)
    })
}

#[derive(Clone, Debug, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Database {
    pub prefix: String,
    pub rows: List<DatabaseRow>,
    pub fields: List<SchemaField>,
    /// The text field that names a row, once the first of them might become another: until then,
    /// and once it is no text field, it is the first (`title_field`).
    pub title: Option<Uuid>,
    /// The table's own view, `Database::VIEW_ID`, and nothing else: any other is a block.
    pub view: List<DatabaseView>,
}

impl Default for Database {
    fn default() -> Self {
        Self::viewed(DatabaseView::default())
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DatabaseRow {
    pub values: Map<Uuid, DatabaseValue>,
    pub links: Links,
    pub page: Option<BlockRef>,
    /// Set as the row is made, or as something is put in one that does not say
    /// (`DatabaseRow::filled`): the first of two who do that at once stays.
    pub made: Option<Made>,
    /// How its cells look, by their fields, where not as those say (`DatabaseRow::style`).
    pub bold: Map<Uuid, bool>,
    pub italic: Map<Uuid, bool>,
    pub align: Map<Uuid, CellAlign>,
    pub color: Map<Uuid, Option<ChoiceColor>>,
    pub highlight: Map<Uuid, Option<ChoiceColor>>,
    pub number: Map<Uuid, NumberFormat>,
}

/// When and by whom a row was made, as whoever made it says. A copy of the row keeps it.
///
/// The account is one of the organization the row was made in: an imported file, or a copy in
/// another organization, may name one that nobody there knows.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Made {
    /// The milliseconds since 1970-01-01 00:00 UTC.
    pub at: i64,
    /// The account, none if it was a local one, whose id names no one elsewhere.
    pub by: Option<Uuid>,
    #[schema(unknown)]
    pub rest: Unknown,
}

impl Made {
    /// `since_epoch` is the time since 1970-01-01 00:00 UTC.
    pub fn new(since_epoch: std::time::Duration, by: Option<Uuid>) -> Self {
        Self {
            at: i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX),
            by,
            rest: Unknown::default(),
        }
    }
}

impl DatabaseRow {
    pub fn values(&self) -> &BTreeMap<Uuid, DatabaseValue> {
        &self.values
    }

    pub fn value(&self, field: Uuid) -> Option<&DatabaseValue> {
        self.values.get(&field)
    }

    /// Why this build does not read all of `field`'s cell, if it does not (`Map::misread`).
    pub fn misread(&self, field: Uuid) -> Option<Misread> {
        let links = unread_links(&self.links).filter(|(held, _)| *held == field);
        let links = links.map(|(_, misread)| misread);
        links.chain(self.values.misread(&field)).max()
    }

    pub fn page(&self) -> Option<Uuid> {
        self.page.map(|page| page.0)
    }

    pub fn links_of(&self, field: Uuid) -> Vec<RowRef> {
        let links = self.links.iter().filter(|(link, _)| link.field == field);
        links.map(|(link, _)| link.target).collect()
    }

    /// What the row holds of `field`: a relation that holds one link has the first of them, and one
    /// with none the value it has in their place, which was typed there or is from before it was a
    /// relation.
    pub fn cell(&self, field: &DatabaseField) -> Option<CellValue> {
        let value = || self.values.get(&field.id).cloned().map(CellValue::Value);
        if field.field_type != DatabaseFieldType::Relation {
            return value();
        }
        let mut links = self.links_of(field.id);
        if !field.relation_options.multiple {
            links.truncate(1);
        }
        match links.is_empty() {
            true => value(),
            false => Some(CellValue::Links(links)),
        }
    }

    pub fn cells(&self, fields: &[DatabaseField]) -> BTreeMap<Uuid, CellValue> {
        let cells = fields.iter();
        cells
            .filter_map(|field| Some((field.id, self.cell(field)?)))
            .collect()
    }

    /// How its cell of `field` looks: as the row says, and where it doesn't, as the field does.
    pub fn style(&self, field: &DatabaseField) -> CellStyle {
        fn said<T: Clone>(own: &Map<Uuid, T>, field: &DatabaseField, otherwise: &T) -> T {
            own.get(&field.id).unwrap_or(otherwise).clone()
        }
        let of_field = &field.style;
        CellStyle {
            bold: said(&self.bold, field, &of_field.bold),
            italic: said(&self.italic, field, &of_field.italic),
            align: said(&self.align, field, &of_field.align),
            color: said(&self.color, field, &of_field.color),
            highlight: said(&self.highlight, field, &of_field.highlight),
            number: said(&self.number, field, &of_field.number),
        }
    }

    /// The edit that has its cell of `field` look as `parts` say, in this row, `row`. What the field
    /// says already the row does not.
    pub fn set_style(
        &self,
        row: ObjectId,
        field: &DatabaseField,
        parts: impl IntoIterator<Item = StylePart>,
    ) -> Edit {
        let looks = self.style(field);
        let parts = parts.into_iter().filter_map(|part| {
            let said = !field.style.says(&part);
            let (own, change) = self.say(row, field.id, &part, said);
            (own != said || !looks.says(&part)).then_some(change)
        });
        parts.collect()
    }

    /// Whether this row, `row`, says such a part of its cell of `field` itself, and the change that
    /// has it say this one, or with `said` false none.
    fn say(&self, row: ObjectId, field: Uuid, part: &StylePart, said: bool) -> (bool, Change) {
        fn put<T: Encode>(
            (held, name): (&Map<Uuid, T>, FieldRef<DatabaseRow, Map<Uuid, T>>),
            (row, field): (ObjectId, Uuid),
            value: Option<&T>,
        ) -> (bool, Change) {
            (held.contains_key(&field), name.put(row, &field, value))
        }
        let at = (row, field);
        match part {
            StylePart::Bold(bold) => put((&self.bold, Self::BOLD), at, said.then_some(bold)),
            StylePart::Italic(italic) => {
                put((&self.italic, Self::ITALIC), at, said.then_some(italic))
            }
            StylePart::Align(align) => put((&self.align, Self::ALIGN), at, said.then_some(align)),
            StylePart::Color(color) => put((&self.color, Self::COLOR), at, said.then_some(color)),
            StylePart::Highlight(highlight) => {
                let held = (&self.highlight, Self::HIGHLIGHT);
                put(held, at, said.then_some(highlight))
            }
            StylePart::Number(number) => {
                put((&self.number, Self::NUMBER), at, said.then_some(number))
            }
        }
    }

    /// The edit that has `field` of this row, `row`, hold `cell` and nothing else, put in it as
    /// `made` says.
    pub fn set_cell(
        &self,
        row: ObjectId,
        field: Uuid,
        cell: Option<CellValue>,
        made: Made,
    ) -> Edit {
        self.set_cells(row, [(field, cell)], made)
    }

    fn set_cells(
        &self,
        row: ObjectId,
        cells: impl IntoIterator<Item = (Uuid, Option<CellValue>)>,
        made: Made,
    ) -> Edit {
        let mut edit = Edit::default();
        let mut fills = false;
        for (field, cell) in cells {
            let (value, links) = match cell {
                Some(CellValue::Value(value)) => (Some(value), Vec::new()),
                Some(CellValue::Links(links)) => (None, links),
                None => (None, Vec::new()),
            };
            fills |= value.is_some() || !links.is_empty();
            let holds = self.values.get(&field).is_some() || self.values.misread(&field).is_some();
            if value.is_some() || links.is_empty() || holds {
                edit.0
                    .extend(Database::set_value(row, field, value.as_ref()).0);
            }
            edit.0.extend(self.set_links(row, field, &links).0);
        }
        if fills {
            edit.0.extend(self.filled(row, made).0);
        }
        edit
    }

    /// The edit, along with one that puts something in this row, `row`, that says it was `made`:
    /// none if it says so already.
    pub fn filled(&self, row: ObjectId, made: Made) -> Edit {
        match self.made {
            None => Self::MADE.set_if(row, &None, &Some(made)).into(),
            Some(_) => Edit::default(),
        }
    }

    /// The edit that makes `targets` what `field` of this row, `row`, links to. A damaged link goes.
    pub fn set_links(&self, row: ObjectId, field: Uuid, targets: &[RowRef]) -> Edit {
        let current = self.links_of(field);
        let damaged = self
            .links
            .unread()
            .filter(|(link, misread)| link.field == field && *misread == Misread::Damaged);
        let held = current.iter().chain(damaged.map(|(link, _)| &link.target));
        let gone = held.filter(|held| !targets.contains(held));
        let added = targets.iter().filter(|wanted| !current.contains(wanted));
        gone.map(|target| Database::unlink(row, field, *target))
            .chain(added.map(|target| Database::link(row, field, *target)))
            .flat_map(|edit| edit.0)
            .collect()
    }

    pub fn links_to(&self, target: RowRef) -> Vec<Uuid> {
        let links = self.links.iter().filter(|(link, _)| link.target == target);
        links.map(|(link, _)| link.field).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inverse {
    /// What its column goes by while it is shown (`ColumnRef::id`).
    pub id: Uuid,
    pub name: String,
    pub source: Uuid,
    pub field: Uuid,
    pub multiple: bool,
    pub rows: BTreeMap<Uuid, Vec<RowRef>>,
}

pub fn inverses(target: Uuid, source: Uuid, database: &Database) -> Vec<Inverse> {
    inverses_of(
        target,
        source,
        database.rows.iter().map(|row| (row.id, &row.value)),
        &database.fields(),
    )
}

/// Those of `fields` that the rows of `target` show the other way round.
pub fn inverse_fields(
    target: Uuid,
    fields: &[DatabaseField],
) -> impl Iterator<Item = &DatabaseField> {
    fields.iter().filter(move |field| {
        field.field_type == DatabaseFieldType::Relation
            && field.relation_options.database == Some(target)
            && !field.relation_options.inverse.trim().is_empty()
    })
}

pub fn inverses_of<'a>(
    target: Uuid,
    source: Uuid,
    rows: impl IntoIterator<Item = (ObjectId, &'a DatabaseRow)>,
    fields: &[DatabaseField],
) -> Vec<Inverse> {
    let fields: Vec<_> = inverse_fields(target, fields).collect();
    if fields.is_empty() {
        return Vec::new();
    }
    let rows: Vec<(ObjectId, &DatabaseRow)> = rows.into_iter().collect();
    fields
        .into_iter()
        .map(|field| {
            let mut linked_from: BTreeMap<Uuid, Vec<RowRef>> = BTreeMap::new();
            for (id, row) in &rows {
                let linked = row.cell(field).map_or_else(Vec::new, CellValue::links);
                for link in linked.into_iter().filter(|link| link.database == target) {
                    linked_from.entry(link.row).or_default().push(RowRef {
                        database: source,
                        row: id.as_uuid(),
                    });
                }
            }
            Inverse {
                id: ColumnRef::inverse(source, field.id).id(),
                name: field.relation_options.inverse.trim().to_owned(),
                source,
                field: field.id,
                multiple: field.relation_options.multiple,
                rows: linked_from,
            }
        })
        .collect()
}

impl Inverse {
    pub fn field(&self) -> DatabaseField {
        DatabaseField {
            id: self.id,
            inverse: Some(ColumnRef::inverse(self.source, self.field)),
            name: self.name.clone(),
            field_type: DatabaseFieldType::Relation,
            enum_options: Vec::new(),
            number_options: Default::default(),
            block_type: None,
            relation_options: DatabaseRelationOptions {
                database: Some(self.source),
                multiple: true,
                inverse: String::new(),
            },
            default: None,
            formula: None,
            style: CellStyle::default(),
            misread: None,
        }
    }

    pub fn shown_on(&self, row: &DatabaseRow, id: Uuid) -> DatabaseRow {
        let mut shown = row.clone();
        self.show_on(&mut shown, id);
        shown
    }

    pub fn show_on(&self, row: &mut DatabaseRow, id: Uuid) {
        let Some(targets) = self.rows.get(&id) else {
            return;
        };
        let links = std::mem::take(&mut row.links);
        row.links = links
            .iter()
            .map(|(link, linked)| (*link, linked.clone()))
            .chain(targets.iter().map(|target| {
                (
                    RowLink {
                        field: self.id,
                        target: *target,
                    },
                    Linked::default(),
                )
            }))
            .collect();
    }

    /// The edit of its database, whose rows `held` reads, that has `wanted` link to `target`,
    /// put in them as `made` says.
    pub fn edits(
        &self,
        target: RowRef,
        wanted: &[RowRef],
        made: &Made,
        held: impl Fn(ObjectId) -> Option<DatabaseRow>,
    ) -> Edit {
        let current = self.rows.get(&target.row).cloned().unwrap_or_default();
        let removed = current.iter().filter(|held| !wanted.contains(held));
        let added = wanted.iter().filter(|link| !current.contains(link));
        removed
            .map(|link| (link, false))
            .chain(added.map(|link| (link, true)))
            .filter(|(link, _)| link.database == self.source)
            .filter_map(|(link, linked)| {
                let row = ObjectId::from_uuid(link.row);
                let held = held(row)?;
                let mut edit = match (linked, self.multiple) {
                    (true, true) => Database::link(row, self.field, target),
                    (false, true) => Database::unlink(row, self.field, target),
                    (true, false) => held.set_links(row, self.field, &[target]),
                    (false, false) => held.set_links(row, self.field, &[]),
                };
                if linked {
                    edit.0.extend(held.filled(row, made.clone()).0);
                }
                Some(edit)
            })
            .flat_map(|edit| edit.0)
            .collect()
    }
}

/// People write short ids down, in commits and pull requests, so how one is made stays as it is.
const SHORT_ID_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SHORT_ID_LEN: usize = 6;

pub fn short_id(prefix: &str, row: Uuid) -> String {
    let mut bits = row.as_u128();
    let mut code = [0u8; SHORT_ID_LEN];
    for slot in code.iter_mut().rev() {
        *slot = SHORT_ID_ALPHABET[(bits & 31) as usize];
        bits >>= 5;
    }
    let code = String::from_utf8_lossy(&code).into_owned();
    match prefix.trim() {
        "" => code,
        prefix => format!("{prefix}-{code}"),
    }
}

fn short_code(text: &str) -> String {
    let code = text.rsplit('-').next().unwrap_or(text);
    code.trim()
        .chars()
        .map(|character| match character.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

impl Database {
    /// The table's own view, the same in every table, so that two people's changes to it meet.
    pub const VIEW_ID: ObjectId =
        ObjectId::from_uuid(Uuid::from_u128(0x6461_7461_6261_7365_2d6f_776e_2d76_6965));

    /// An empty table that shows itself as `view` says.
    pub fn viewed(view: DatabaseView) -> Self {
        Self {
            prefix: String::new(),
            rows: List::default(),
            fields: List::default(),
            title: None,
            view: List::with_ids([(Self::VIEW_ID, view)]),
        }
    }

    pub fn fields(&self) -> Vec<DatabaseField> {
        read_fields(&self.fields)
    }

    pub fn title_field(&self) -> Option<Uuid> {
        title_field(&self.fields(), self.title)
    }

    pub fn set_prefix(prefix: impl Into<String>) -> Edit {
        Self::PREFIX
            .set(ObjectId::ROOT, &prefix.into().trim().to_owned())
            .into()
    }

    pub fn short_id(&self, row: ObjectId) -> String {
        short_id(&self.prefix, row.as_uuid())
    }

    pub fn find_short_id(&self, text: &str) -> Option<ObjectId> {
        match self.rows_with_short_id(text).as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    pub fn rows_with_short_id(&self, text: &str) -> Vec<ObjectId> {
        let wanted = short_code(text);
        if wanted.len() != SHORT_ID_LEN {
            return Vec::new();
        }
        self.rows
            .iter()
            .map(|row| row.id)
            .filter(|id| short_id("", id.as_uuid()) == wanted)
            .collect()
    }

    pub fn title(&self, row: ObjectId, title_field: Option<Uuid>) -> String {
        let title = title_field
            .zip(self.rows.get(row))
            .and_then(|(field, row)| match row.value(field) {
                Some(DatabaseValue::String(text)) if !text.trim().is_empty() => Some(text.clone()),
                Some(_) => None,
                None => row.misread(field).map(|misread| unread(misread).to_owned()),
            });
        title.unwrap_or_else(|| self.short_id(row))
    }

    pub fn index_of(&self, row: ObjectId) -> Option<usize> {
        self.rows.iter().position(|item| item.id == row)
    }

    pub fn add_row<C: Into<CellValue>>(
        made: Made,
        cells: impl IntoIterator<Item = (Uuid, C)>,
    ) -> (ObjectId, Edit) {
        let cells = cells.into_iter().map(|(field, cell)| (field, cell.into()));
        let (values, links) = stored(cells);
        let row = DatabaseRow {
            values,
            links,
            made: Some(made),
            ..DatabaseRow::default()
        };
        let (id, change) = Self::ROWS.insert(ObjectId::ROOT, Anchor::End, &row);
        (id, change.into())
    }

    pub fn set_value(row: ObjectId, field: Uuid, value: Option<&DatabaseValue>) -> Edit {
        DatabaseRow::VALUES.put(row, &field, value).into()
    }

    pub fn link(row: ObjectId, field: Uuid, target: RowRef) -> Edit {
        DatabaseRow::LINKS
            .put(row, &RowLink { field, target }, Some(&Linked::default()))
            .into()
    }

    pub fn unlink(row: ObjectId, field: Uuid, target: RowRef) -> Edit {
        DatabaseRow::LINKS
            .put(row, &RowLink { field, target }, None)
            .into()
    }

    pub fn set_page(row: ObjectId, page: Option<Uuid>) -> Edit {
        DatabaseRow::PAGE.set(row, &page.map(BlockRef)).into()
    }

    pub fn move_row(row: ObjectId, after: Option<ObjectId>) -> Edit {
        let anchor = after.map_or(Anchor::Start, Anchor::After);
        Self::ROWS.move_into(ObjectId::ROOT, anchor, row).into()
    }

    pub fn remove_row(row: ObjectId) -> Edit {
        Change::remove(row).into()
    }

    /// The edit that removes `row` and every link to it of the rows of this database, `database`,
    /// whose fields are `fields`. One that holds one link is left empty where it showed `row`, never
    /// with another that two people set at once.
    pub fn remove_row_and_links(
        content: &DatabaseContent,
        database: Uuid,
        fields: &[DatabaseField],
        row: ObjectId,
    ) -> Edit {
        let gone = RowRef {
            database,
            row: row.as_uuid(),
        };
        let single = |field: Uuid| {
            let mut fields = fields.iter();
            fields.any(|held| held.id == field && !held.relation_options.multiple)
        };
        let mut edit = Self::remove_row(row);
        let linking = content
            .fields_in(ObjectId::ROOT, Self::ROWS)
            .filter(|(id, fields)| *id != row && fields.mention(gone.row));
        for (id, _) in linking {
            let Some(other) = content.read::<DatabaseRow>(id) else {
                continue;
            };
            for field in other.links_to(gone) {
                let emptied = single(field) && other.links_of(field).first() == Some(&gone);
                let unlinked = match emptied {
                    true => other.set_links(id, field, &[]),
                    false => Self::unlink(id, field, gone),
                };
                edit.0.extend(unlinked.0);
            }
        }
        edit
    }

    /// The edit that has every cell of `field` look as `part` says, those made later too.
    pub fn style_field(content: &DatabaseContent, field: Uuid, part: &StylePart) -> Edit {
        let mut edit = SchemaField::set_style(field, part);
        for id in content.ids(ObjectId::ROOT, Self::ROWS) {
            let row = content.read::<DatabaseRow>(id).unwrap_or_default();
            let (own, unsaid) = row.say(id, field, part, false);
            edit.0.extend(own.then_some(unsaid));
        }
        edit
    }

    /// The edit that has each cell of `field` worked out from `formula`, or with none hold what is
    /// put in it. What the cells held goes.
    pub fn work_out_field(
        content: &DatabaseContent,
        field: Uuid,
        formula: Option<Formula>,
    ) -> Edit {
        let mut edit = SchemaField::set_formula(field, formula);
        for id in content.ids(ObjectId::ROOT, Self::ROWS) {
            let values = content.field(id, DatabaseRow::VALUES);
            if values.contains_key(&field) || values.misread(&field) == Some(Misread::Damaged) {
                edit.0.extend(Self::set_value(id, field, None).0);
            }
        }
        edit
    }

    /// Whether a formula of the table names `row`.
    fn is_in_a_formula(content: &DatabaseContent, row: Uuid) -> bool {
        let names = |formula: &Formula| formula.own_rows().any(|named| named == row);
        let fields = content.fields_in(ObjectId::ROOT, Self::FIELDS);
        let mut fields = fields.filter(|(_, held)| held.mention(row));
        let rows = content.fields_in(ObjectId::ROOT, Self::ROWS);
        let mut rows = rows.filter(|(_, held)| held.mention(row));
        fields.any(|(id, _)| {
            let formula = content.field(id, SchemaField::FORMULA);
            formula.is_some_and(|formula| names(&formula))
        }) || rows.any(|(id, _)| {
            let values = content.field(id, DatabaseRow::VALUES);
            values
                .values()
                .any(|value| matches!(value, DatabaseValue::Formula(formula) if names(formula)))
        })
    }

    /// The edit that sets `field` of the row at `row` (`set_cells`), of a table no other names.
    pub fn set_cell(
        content: &DatabaseContent,
        made: Made,
        row: usize,
        field: Uuid,
        cell: Option<CellValue>,
    ) -> Edit {
        Self::set_cells(content, made, [(row, field, cell)], false)
    }

    /// The edit that sets fields of the rows at these places: rows past the end are made as `made`
    /// says, with those before them blank, and cells emptied take the blank rows they leave at the
    /// end with them, however those are styled. A row that a formula of the table names stays, and
    /// with `others_refer`, which is whether another table names this one, so does every row: its
    /// formulas may, and are not at hand.
    pub fn set_cells(
        content: &DatabaseContent,
        made: Made,
        cells: impl IntoIterator<Item = (usize, Uuid, Option<CellValue>)>,
        others_refer: bool,
    ) -> Edit {
        let rows = content.ids(ObjectId::ROOT, Self::ROWS);
        let mut set: BTreeMap<usize, BTreeMap<Uuid, Option<CellValue>>> = BTreeMap::new();
        for (row, field, cell) in cells {
            if cell.is_some() || row < rows.len() {
                set.entry(row).or_default().insert(field, cell);
            }
        }
        let past = set.split_off(&rows.len());
        let empties = !others_refer
            && past.is_empty()
            && set
                .values()
                .any(|cells| cells.values().any(Option::is_none));
        let trailing = rows.iter().enumerate().rev().filter(|_| empties);
        let trailing = trailing.take_while(|(at, id)| {
            let cells = set.get(at);
            let emptied = |field: &Uuid| cells.is_some_and(|cells| cells.get(field) == Some(&None));
            let row = content.read::<DatabaseRow>(**id).unwrap_or_default();
            let unread = row.values.unread().map(|(key, _)| key);
            let links = row.links.iter().map(|(link, _)| &link.field);
            let links = links.chain(row.links.unread().map(|(link, _)| &link.field));
            row.values.keys().chain(unread).chain(links).all(emptied)
                && cells.is_none_or(|cells| cells.values().all(Option::is_none))
                && !Self::is_in_a_formula(content, id.as_uuid())
        });
        let trailing: Vec<ObjectId> = trailing.map(|(_, id)| *id).collect();

        let mut edit = Edit::default();
        for (at, cells) in set {
            let held = content.read::<DatabaseRow>(rows[at]).unwrap_or_default();
            edit.0
                .extend(held.set_cells(rows[at], cells, made.clone()).0);
        }
        edit.0.extend(trailing.into_iter().map(|id| {
            // What it holds besides its cells stays with it.
            let blank = DatabaseRow {
                values: Map::default(),
                links: Links::default(),
                page: None,
                ..content.read(id).unwrap_or_default()
            };
            Change::remove_if(id, &blank)
        }));
        let Some((end, _)) = past.last_key_value() else {
            return edit;
        };
        let blank = DatabaseRow::default();
        let mut last = rows.last().copied();
        let mut filled = Edit::default();
        for at in rows.len()..=*end {
            let anchor = last.map_or(Anchor::Start, Anchor::After);
            let (id, inserted) = Self::ROWS.insert(ObjectId::ROOT, anchor, &blank);
            edit.0.push(inserted);
            if let Some(cells) = past.get(&at) {
                filled
                    .0
                    .extend(blank.set_cells(id, cells.clone(), made.clone()).0);
            }
            last = Some(id);
        }
        edit.0.extend(filled.0);
        edit
    }
}

impl HoldsFields for Database {
    const HELD: FieldRef<Self, List<SchemaField>> = Self::FIELDS;

    fn keeping_title(content: &Document<Self>, change: Change) -> Edit {
        let named = content.field(ObjectId::ROOT, Self::TITLE);
        let title = title_field(&Self::fields_of(content), named);
        let title = title.filter(|title| named != Some(*title));
        let kept = title.map(|title| Self::TITLE.set(ObjectId::ROOT, &Some(title)));
        kept.into_iter().chain([change]).collect()
    }
}

impl Root for Database {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x0064_6174_6162_6173_652d_626c_6f63_6b01);

    /// One document per row, keyed by its id and named by its short id: its non-empty text
    /// (`String`) cells, one per line, in the order of their fields. Other cells are not
    /// indexed. A tracker's issues are rows and answer the same way.
    fn search_text_in(
        document: &Document<Self>,
        _: &std::collections::HashSet<be_block_content::PartRef>,
    ) -> Vec<be_block_content::SearchDocument> {
        let database = document.root();
        database
            .rows
            .iter()
            .map(|row| {
                let cells = database.fields.iter();
                let cells: Vec<&str> = cells
                    .filter_map(|field| match row.values.get(&field.id.as_uuid())? {
                        DatabaseValue::String(text) if !text.is_empty() => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                be_block_content::SearchDocument {
                    key: row.id.as_uuid().to_string(),
                    source: None,
                    name: Some(database.short_id(row.id)),
                    body: Some(cells.join("\n")),
                }
            })
            .collect()
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let (old, new) = match change {
            ChildChange::Add(_) | ChildChange::Reorder { .. } => return None,
            ChildChange::Delete(old) => (old, None),
            ChildChange::Replace { old, new } => (old, Some(new)),
        };
        let replaced = |value: &DatabaseValue| match value {
            DatabaseValue::Block(block) if *block == old => Some(new.map(DatabaseValue::Block)),
            // Of a table that is gone it goes on naming it, to be right again once that is back.
            DatabaseValue::Formula(formula) => {
                let formula = new.and_then(|new| formula.relinked(old, new))?;
                Some(Some(DatabaseValue::Formula(formula)))
            }
            _ => None,
        };
        let rest = new.map_or_else(Edit::default, |new| {
            let mut edit = Self::fields_relinked(document, old, new);
            let view = document.read::<DatabaseView>(Self::VIEW_ID);
            let view = view.map(|view| view.relinked(Self::VIEW_ID, old, new));
            edit.0.extend(view.unwrap_or_default().0);
            edit
        });
        Some(
            document
                .referencing::<DatabaseRow>(old)
                .iter()
                .flat_map(|row| {
                    let values = row.values.iter().filter_map(|(field, value)| {
                        let next = replaced(value)?;
                        Some(DatabaseRow::VALUES.put(row.id, field, next.as_ref()))
                    });
                    let page = (row.page() == Some(old))
                        .then(|| DatabaseRow::PAGE.set(row.id, &new.map(BlockRef)));
                    let links = relinked(&row.links, old, new);
                    let links = links.map(|(link, linked)| {
                        DatabaseRow::LINKS.put(row.id, &link, linked.as_ref())
                    });
                    values.chain(page).chain(links).collect::<Vec<_>>()
                })
                .chain(rest.0)
                .collect(),
        )
    }

    fn describe(document: &Document<Self>, metadata: &mut be_block_content::BlockMetadata) {
        let prefix = document.field(ObjectId::ROOT, Self::PREFIX);
        metadata.insert(
            &be_block_content::metadata::ROW_PREFIX,
            &be_block_content::metadata::clip_name(prefix.trim()).to_owned(),
        );
    }
}

pub type DatabaseContent = Document<Database>;
