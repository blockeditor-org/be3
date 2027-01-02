//! A table's rows with what its formulas come to in them, and the tables those name.

use std::cell::{Cell as Once, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, btree_map};
use std::ops::Deref;
use std::rc::Rc;

use be_sdk_beui::be_block_content::{BlockContent as _, ObjectId, Touched};
use be_sdk_beui::beui::clock;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{ContentProjection, Editor, EditorExt as _, LiveExt as _, Search};
use be_sdk_formula::{Book, Cell, Column, Error, Place, Row, Source, Table, Value, mentioned};
use be_sdk_ui_database::{ValueLabels, parse_cell_value, shown_text};
use be_type_database::database::{
    CellValue, Database, DatabaseContent, DatabaseRow, DatabaseValue, Inverse,
};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType, HoldsFields as _};
use be_type_database::database_view::ColumnRef;
use be_type_database::formula::{Formula, FormulaPiece};
use uuid::Uuid;

/// How many tables are looked through for the one a formula names.
const MOST_NAMED: u32 = 20;
const MINUTES_IN_A_DAY: i64 = 24 * 60;

/// What a cell that is worked out comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Working {
    pub formula: Formula,
    /// Whether the formula is its column's, as the cell has none of its own.
    pub is_of_column: bool,
    /// Why it comes to nothing.
    pub error: Option<Error>,
}

/// A row with what its formulas come to in their place. One that comes to nothing is still there.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkedRow {
    pub row: Rc<DatabaseRow>,
    workings: Option<Rc<BTreeMap<Uuid, Working>>>,
}

impl WorkedRow {
    pub fn working(&self, field: Uuid) -> Option<&Working> {
        self.workings.as_ref()?.get(&field)
    }
}

impl Deref for WorkedRow {
    type Target = DatabaseRow;

    fn deref(&self) -> &DatabaseRow {
        &self.row
    }
}

/// What a table's cells read as besides what its content holds.
#[derive(Clone, Copy)]
pub(crate) struct Around {
    pub inverses: Memo<Vec<Inverse>>,
    pub labels: Reader<ValueLabels>,
}

/// What there is of a table to read.
#[derive(Clone, PartialEq)]
enum State {
    Loading,
    Denied,
    Gone,
    Here,
}

struct Followed {
    content: ContentProjection<DatabaseContent>,
    around: Around,
    /// Its columns in its own order, those that rows of others fill in last.
    fields: Rc<Vec<DatabaseField>>,
    source: Memo<(State, String)>,
    /// Whether it is in the book: the table shown is once a formula is in it or typed.
    is_kept: bool,
}

struct Inner {
    editor: Editor,
    table: Memo<Option<Uuid>>,
    rows: KeyedStore<ObjectId, WorkedRow>,
    book: RefCell<Book>,
    followed: RefCell<HashMap<Uuid, Followed>>,
    /// The tables its formulas name, and the formulas of those.
    named: Signal<BTreeSet<Uuid>>,
    /// Something in the book is another.
    changed: Trigger,
}

/// The rows of a table shown, and the book its formulas are worked out in, which has the tables
/// they name too. A table without formulas is in no book.
#[derive(Clone, Copy)]
pub(crate) struct Sheets {
    inner: Stored<Inner>,
}

impl Sheets {
    pub fn new(
        editor: Editor,
        table: Memo<Option<Uuid>>,
        around: Around,
        other: impl Fn(Uuid) -> Around + 'static,
    ) -> Self {
        let named = create_signal(BTreeSet::new());
        let sheets = Self {
            inner: store(Inner {
                editor,
                table,
                rows: KeyedStore::new(),
                book: RefCell::default(),
                followed: RefCell::default(),
                named,
                changed: create_trigger(),
            }),
        };
        create_binding(move || match table.get() {
            Some(table) => sheets.follow(table, around),
            None => sheets.rows().reconcile_owned([]),
        });
        let others = KeyedItems::new(move |table: Uuid| sheets.follow(table, other(table)));
        create_binding(move || {
            let own = table.get();
            for named in named.get().into_iter().filter(|named| Some(*named) != own) {
                others.entry(named);
            }
        });
        create_binding(move || {
            let today = clock::today().days();
            untrack(|| {
                let inner = sheets.inner.value();
                let places = inner.book.borrow_mut().set_today(today);
                sheets.show(places);
            });
        });
        sheets
    }

    /// Each row of the table, under a signal of its own.
    pub fn rows(&self) -> KeyedStore<ObjectId, WorkedRow> {
        self.inner.value().rows
    }

    /// Subscribes the running computation to everything the formulas read.
    pub fn track(&self) {
        self.inner.value().changed.track();
    }

    /// Reads the book and the id of the table shown, which is in it from now on.
    pub fn with<T>(&self, read: impl FnOnce(&mut Book, Uuid) -> T) -> Option<T> {
        let inner = self.inner.value();
        let own = inner.table.get_untracked()?;
        self.keep(own);
        let mut book = inner.book.borrow_mut();
        Some(read(&mut book, own))
    }

    /// Has the table shown in the book.
    fn keep(&self, own: Uuid) {
        let inner = self.inner.value();
        let content = match inner.followed.borrow_mut().get_mut(&own) {
            Some(followed) if !followed.is_kept => {
                followed.is_kept = true;
                followed.content
            }
            _ => return,
        };
        untrack(|| content.read(|content| self.put_table(own, Some(content)))).ok();
    }

    /// Has the tables that a formula typed names in the book, and returns whether they are there,
    /// each that is found. Tracked.
    pub fn seek(&self, typed: &str) -> bool {
        let inner = self.inner.value();
        inner.changed.track();
        let named = mentioned(typed).into_iter().map(|name| {
            if inner.book.borrow().table_called(&name).is_some() {
                return true;
            }
            let Some(table) = self.called(&name) else {
                return false;
            };
            let Some(table) = table else {
                return true;
            };
            self.name([table]);
            let followed = inner.followed.borrow();
            let source = followed.get(&table).map(|followed| followed.source);
            drop(followed);
            source.is_some_and(|source| source.get().0 != State::Loading)
        });
        // Each is looked for, whether or not one before it is there.
        named.collect::<Vec<bool>>().into_iter().all(|there| there)
    }

    /// The table that goes by `name`, once it is looked for. Tracked.
    fn called(&self, name: &str) -> Option<Option<Uuid>> {
        let found = self.tables_named(name)?.into_iter();
        let mut found = found.filter(|(_, held)| held.to_lowercase() == name.to_lowercase());
        Some(found.next().map(|(table, _)| table))
    }

    /// The tables whose names `text` may mean. Tracked.
    pub fn tables_named(&self, text: &str) -> Option<Vec<(Uuid, String)>> {
        let found = self.inner.value().editor.search(Search {
            text: text.to_owned(),
            types: vec![DatabaseContent::CONTENT_TYPE],
            most: MOST_NAMED,
            ..Search::default()
        });
        let named = found.get()?.names.into_iter();
        Some(named.map(|block| (block.block_id, block.name)).collect())
    }

    /// Follows the tables named so far, and these.
    fn name(&self, tables: impl IntoIterator<Item = Uuid>) {
        let named = self.inner.value().named;
        let mut new = tables.into_iter().peekable();
        if new.peek().is_none() {
            return;
        }
        let new: Vec<Uuid> = named.with_untracked(|held| {
            let new = new.filter(|table| !held.contains(table));
            new.collect()
        });
        if !new.is_empty() {
            named.update(|held| held.extend(new));
        }
    }

    fn follow(self, table: Uuid, around: Around) {
        let inner = self.inner.value();
        let editor = inner.editor;
        let content = editor.content_signal::<DatabaseContent>(table);
        let source = create_memo(move || {
            let info = editor.info(table).get();
            let name = info.as_ref().and_then(|info| info.name());
            let state = match info {
                Some(info) if info.no_access() => State::Denied,
                Some(info) if info.deleted => State::Gone,
                _ if content.ready().is_ok() => State::Here,
                _ => State::Loading,
            };
            (state, name.unwrap_or_default())
        });
        let followed = Followed {
            content,
            around,
            fields: Rc::default(),
            source,
            is_kept: inner.table.get_untracked() != Some(table),
        };
        inner.followed.borrow_mut().insert(table, followed);
        content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, touched| {
            untrack(|| self.take(table, content, touched))
        });
        let first = Once::new(true);
        create_binding(move || {
            source.track();
            around.inverses.track();
            around.labels.track();
            if !first.replace(false) {
                untrack(|| {
                    let is_kept = self.followed(table, |followed| followed.is_kept) == Some(true);
                    let read = content.read(|content| {
                        self.read_fields(table, content);
                        if is_kept {
                            let places = self.put_table(table, Some(content));
                            self.show_from(table, content, places);
                        }
                    });
                    // One that is denied or gone has no content to read.
                    if read.is_err() && is_kept {
                        let places = self.put_table(table, None);
                        self.show(places);
                    }
                });
            }
        });
    }

    /// Takes in what an edit of a table `touched`.
    fn take(self, table: Uuid, content: &DatabaseContent, touched: &[Touched]) {
        let inner = self.inner.value();
        let everything = touched.contains(&Touched::Everything);
        let is_field = |touched: &Touched| match touched {
            Touched::Subtree(id) => content
                .index_of(ObjectId::ROOT, Database::FIELDS, *id)
                .is_some(),
            touched => *touched == Touched::Field(ObjectId::ROOT, Database::FIELDS.index()),
        };
        let fields = everything || touched.iter().any(is_field);
        if fields {
            self.read_fields(table, content);
        }
        let of_rows = Touched::Field(ObjectId::ROOT, Database::ROWS.index());
        let ordered = everything || touched.contains(&of_rows);
        let changed: BTreeSet<ObjectId> = match fields {
            true => {
                let rows = content.ids(ObjectId::ROOT, Database::ROWS);
                rows.into_iter().collect()
            }
            false => {
                let rows = touched.iter().filter_map(|touched| match touched {
                    Touched::Subtree(id) => content
                        .index_of(ObjectId::ROOT, Database::ROWS, *id)
                        .map(|_| *id),
                    _ => None,
                });
                rows.collect()
            }
        };
        let read = changed.into_iter();
        let mut read: BTreeMap<ObjectId, DatabaseRow> = read
            .filter_map(|id| Some((id, content.read(id)?)))
            .collect();
        let was_kept = self.followed(table, |followed| followed.is_kept) == Some(true);
        let is_kept = was_kept || {
            let of_fields = self.followed(table, |followed| {
                followed.fields.iter().any(|field| field.formula.is_some())
            });
            let is_formula = |value: &DatabaseValue| matches!(value, DatabaseValue::Formula(_));
            of_fields == Some(true)
                || (read.values()).any(|row| row.values.values().any(is_formula))
        };
        let mut places = Vec::new();
        if is_kept {
            places = match fields || ordered || !was_kept {
                true => self.put_table(table, Some(content)),
                false => self.put_rows(table, &read),
            };
        }
        if inner.table.get_untracked() != Some(table) {
            self.show(places);
            return;
        }
        let rows = inner.rows;
        for row in rows_among(&places, table) {
            if let btree_map::Entry::Vacant(entry) = read.entry(row)
                && let Some(row) = content.read(row)
            {
                entry.insert(row);
            }
        }
        let mut worked = self.worked(table, read);
        if everything {
            let ids = content.ids(ObjectId::ROOT, Database::ROWS).into_iter();
            rows.reconcile_owned(ids.filter_map(|id| Some((id, worked.remove(&id)?))));
        } else {
            rows.batch(|| {
                for (id, row) in worked {
                    rows.set(id, row);
                }
                if ordered {
                    rows.arrange(content.ids(ObjectId::ROOT, Database::ROWS));
                }
            });
        }
        inner.changed.notify();
    }

    fn read_fields(&self, table: Uuid, content: &DatabaseContent) {
        let inner = self.inner.value();
        let mut followed = inner.followed.borrow_mut();
        let Some(followed) = followed.get_mut(&table) else {
            return;
        };
        let mut fields = Database::fields_of(content);
        fields.extend(
            (followed.around.inverses)
                .with_untracked(|held| held.iter().map(Inverse::field).collect::<Vec<_>>()),
        );
        followed.fields = Rc::new(fields);
    }

    /// Puts the whole table in the book, of whose content there may be none, and returns what
    /// `Book::set_table` does.
    fn put_table(&self, table: Uuid, content: Option<&DatabaseContent>) -> Vec<Place> {
        let inner = self.inner.value();
        let Some((fields, around, source)) = self.followed(table, |followed| {
            let source = followed.source.get_untracked();
            (Rc::clone(&followed.fields), followed.around, source)
        }) else {
            return Vec::new();
        };
        let (state, name) = source;
        let source = match (state, content) {
            (State::Denied, _) => Source::Denied,
            (State::Gone, _) => Source::Gone,
            (State::Loading, _) if inner.table.get_untracked() != Some(table) => Source::Loading,
            (_, None) => Source::Loading,
            (State::Loading | State::Here, Some(content)) => {
                let rows = around.labels.with_untracked(|labels| {
                    let rows = content.ids(ObjectId::ROOT, Database::ROWS).into_iter();
                    let rows = rows.filter_map(|id| {
                        let held = content.read::<DatabaseRow>(id)?;
                        Some(row(held, id, &fields, around.inverses, labels))
                    });
                    rows.collect::<Vec<Row>>()
                });
                let of_fields = fields.iter().filter_map(|field| field.formula.as_ref());
                let of_fields = of_fields
                    .flat_map(|formula| formula.pieces.iter().filter_map(FormulaPiece::table));
                self.name(of_fields.chain(rows.iter().flat_map(tables_of)));
                Source::Table(Table {
                    name,
                    columns: fields.iter().map(column).collect(),
                    rows,
                })
            }
        };
        if let Some(followed) = inner.followed.borrow_mut().get_mut(&table) {
            followed.is_kept = true;
        }
        inner.book.borrow_mut().set_table(table, source)
    }

    fn put_rows(&self, table: Uuid, rows: &BTreeMap<ObjectId, DatabaseRow>) -> Vec<Place> {
        let inner = self.inner.value();
        let Some((fields, around)) = self.followed(table, |followed| {
            (Rc::clone(&followed.fields), followed.around)
        }) else {
            return Vec::new();
        };
        let mut places = Vec::new();
        for (id, held) in rows {
            let row = (around.labels)
                .with_untracked(|labels| row(held.clone(), *id, &fields, around.inverses, labels));
            self.name(tables_of(&row));
            places.extend(inner.book.borrow_mut().set_row(table, row));
        }
        places
    }

    fn followed<T>(&self, table: Uuid, read: impl FnOnce(&Followed) -> T) -> Option<T> {
        let inner = self.inner.value();
        let followed = inner.followed.borrow();
        followed.get(&table).map(read)
    }

    /// Works out again the cells of the table shown that are among `places`.
    fn show(&self, places: Vec<Place>) {
        let inner = self.inner.value();
        let Some(own) = inner.table.get_untracked() else {
            return;
        };
        if let Some(content) = self.followed(own, |followed| followed.content) {
            content
                .read(|content| self.show_from(own, content, places))
                .ok();
        }
    }

    /// As `show`, with the content of `table` at hand, which may be another.
    fn show_from(&self, table: Uuid, content: &DatabaseContent, places: Vec<Place>) {
        let inner = self.inner.value();
        if inner.table.get_untracked() != Some(table) {
            self.show(places);
            return;
        }
        let rows = rows_among(&places, table).into_iter();
        let rows = rows.filter(|row| inner.rows.contains(row));
        let worked = self.worked(table, rows.filter_map(|id| Some((id, content.read(id)?))));
        inner.rows.batch(|| {
            for (id, row) in worked {
                inner.rows.set(id, row);
            }
        });
        inner.changed.notify();
    }

    /// The rows with what their formulas come to.
    fn worked(
        &self,
        table: Uuid,
        rows: impl IntoIterator<Item = (ObjectId, DatabaseRow)>,
    ) -> HashMap<ObjectId, WorkedRow> {
        let inner = self.inner.value();
        let held = self.followed(table, |followed| {
            (Rc::clone(&followed.fields), followed.is_kept)
        });
        let (fields, is_kept) = held.unwrap_or_default();
        let rows = rows.into_iter().map(|(id, row)| {
            let row = match is_kept {
                true => work_out(row, id, table, &fields, &mut inner.book.borrow_mut()),
                false => WorkedRow {
                    row: Rc::new(row),
                    workings: None,
                },
            };
            (id, row)
        });
        rows.collect()
    }
}

/// The rows of `table` that `places` are in.
fn rows_among(places: &[Place], table: Uuid) -> BTreeSet<ObjectId> {
    let places = places.iter().filter(|place| place.table == table);
    places.map(|place| ObjectId::from_uuid(place.row)).collect()
}

/// The tables that the formulas of a row's own cells name.
fn tables_of(row: &Row) -> impl Iterator<Item = Uuid> {
    let formulas = row.cells.values().filter_map(|cell| match cell {
        Cell::Formula(formula) => Some(formula),
        Cell::Value(_) => None,
    });
    formulas.flat_map(|formula| formula.pieces.iter().filter_map(FormulaPiece::table))
}

fn work_out(
    mut row: DatabaseRow,
    id: ObjectId,
    table: Uuid,
    fields: &[DatabaseField],
    book: &mut Book,
) -> WorkedRow {
    let mut workings = BTreeMap::new();
    for field in fields.iter().filter(|field| !field.is_newer()) {
        let (formula, is_of_column) = match (row.cell(field), &field.formula) {
            (Some(CellValue::Value(DatabaseValue::Formula(formula))), _) => (formula, false),
            (None, Some(formula)) if row.misread(field.id).is_none() => (formula.clone(), true),
            _ => continue,
        };
        let place = Place {
            table,
            column: field.column(),
            row: id.as_uuid(),
        };
        let (value, error) = match book.value(place) {
            Value::Error(error) => (Some(DatabaseValue::Formula(formula.clone())), Some(error)),
            value => (held_as(value, field), None),
        };
        row.values.set(field.id, value);
        let working = Working {
            formula,
            is_of_column,
            error,
        };
        workings.insert(field.id, working);
    }
    WorkedRow {
        row: Rc::new(row),
        workings: (!workings.is_empty()).then(|| Rc::new(workings)),
    }
}

/// What a cell of `field` holds that is worked out as `value`: that as it is where it is none the
/// field takes.
pub(crate) fn held_as(value: Value, field: &DatabaseField) -> Option<DatabaseValue> {
    let text = value.text();
    Some(match (field.field_type, value) {
        (_, Value::Blank | Value::Error(_)) => return None,
        (DatabaseFieldType::String, _) => DatabaseValue::String(text),
        (DatabaseFieldType::Enum, Value::Named { id, .. }) if field.option(id).is_some() => {
            DatabaseValue::Enum(id)
        }
        (DatabaseFieldType::Block, Value::Named { id, .. }) => DatabaseValue::Block(id),
        (DatabaseFieldType::LocalDateTime, Value::Date(days)) => {
            DatabaseValue::LocalDateTime(days * MINUTES_IN_A_DAY)
        }
        (_, Value::Number(number)) => DatabaseValue::Number(number),
        (_, Value::Bool(held)) => DatabaseValue::Boolean(held),
        (_, Value::Date(days)) => DatabaseValue::Date(days),
        (_, Value::Time(minutes)) => DatabaseValue::LocalDateTime(minutes),
        (_, Value::Text(_) | Value::Named { .. }) => {
            parse_cell_value(&text, field).unwrap_or(DatabaseValue::String(text))
        }
    })
}

fn column(field: &DatabaseField) -> Column {
    let options = field.enum_options.iter();
    Column {
        column: field.column(),
        name: field.name.clone(),
        options: options
            .map(|option| (option.id, option.name.clone()))
            .collect(),
        formula: field.formula.clone().filter(|_| !field.is_newer()),
    }
}

fn row(
    mut row: DatabaseRow,
    id: ObjectId,
    fields: &[DatabaseField],
    inverses: Memo<Vec<Inverse>>,
    labels: &ValueLabels,
) -> Row {
    let id = id.as_uuid();
    inverses.with_untracked(|inverses| {
        for inverse in inverses {
            inverse.show_on(&mut row, id);
        }
    });
    let cells = fields.iter().filter_map(|field| {
        let cell = cell(&row, field, labels)?;
        Some((field.column(), cell))
    });
    Row {
        id,
        cells: cells.collect::<HashMap<ColumnRef, Cell>>(),
    }
}

/// What a formula reads in a row's cell of `field`.
pub(crate) fn cell(row: &DatabaseRow, field: &DatabaseField, labels: &ValueLabels) -> Option<Cell> {
    if field.is_newer() || row.misread(field.id).is_some() {
        return Some(Cell::Value(Value::Error(Error::Unread)));
    }
    let held = row.cell(field)?;
    let named = |id: Uuid| Value::Named {
        id,
        name: shown_text(&held, field, labels),
    };
    Some(Cell::Value(match &held {
        CellValue::Links(links) => match links[..] {
            [link] => named(link.row),
            _ => Value::Text(shown_text(&held, field, labels)),
        },
        CellValue::Value(value) => match value {
            DatabaseValue::Formula(formula) => return Some(Cell::Formula(formula.clone())),
            DatabaseValue::String(text) => Value::Text(text.clone()),
            DatabaseValue::Number(number) => Value::Number(*number),
            DatabaseValue::Boolean(held) => Value::Bool(*held),
            DatabaseValue::Date(days) => Value::Date(*days),
            DatabaseValue::LocalDateTime(minutes) => Value::Time(*minutes),
            DatabaseValue::Enum(id) | DatabaseValue::Block(id) => named(*id),
            DatabaseValue::Color(_) => Value::Text(shown_text(&held, field, labels)),
        },
    }))
}
