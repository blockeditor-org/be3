use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use be_type_database::database_view::ColumnRef;
use be_type_database::formula::{CellPlace, Formula};
use uuid::Uuid;

use crate::compile::{Compiled, Reference, compile};
use crate::evaluate::Evaluator;
use crate::value::{Error, Gone, Value};

/// A table as formulas read it. Its columns and rows stand in the table's own order, which A1 counts
/// by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub column: ColumnRef,
    pub name: String,
    /// The choices it has, and what each is called.
    pub options: Vec<(Uuid, String)>,
    /// What each cell is worked out from that holds nothing of its own.
    pub formula: Option<Formula>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: Uuid,
    /// None for a blank cell. Several links are one `Value::Text` of the rows' names, with `, `
    /// between them.
    pub cells: HashMap<ColumnRef, Cell>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Value(Value),
    Formula(Formula),
}

/// What there is of a table that formulas name.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Source {
    #[default]
    Loading,
    /// This person may not read it.
    Denied,
    /// It was deleted.
    Gone,
    Table(Table),
}

/// A cell of a table.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Place {
    pub table: Uuid,
    pub column: ColumnRef,
    pub row: Uuid,
}

impl Place {
    pub(crate) fn of(table: Uuid, at: &CellPlace) -> Self {
        Self {
            table,
            column: at.column,
            row: at.row,
        }
    }

    /// The cell of `column` in the same row.
    pub(crate) fn beside(self, column: ColumnRef) -> Self {
        Self { column, ..self }
    }
}

/// The tables whose formulas are worked out together. It works one out as its value is asked for,
/// and keeps that until something it was worked out from changes.
#[derive(Default)]
pub struct Book {
    sheets: HashMap<Uuid, Sheet>,
    formulas: HashMap<Holder, Held>,
    /// The formulas that read something, so that a change finds those it is for.
    readers: HashMap<Read, HashSet<Holder>>,
    worked: HashMap<Place, Value>,
    /// The columns whose every formula is worked out, so that not every cell that reads one looks.
    worked_columns: HashSet<(Uuid, ColumnRef)>,
    today: i64,
}

#[derive(Default)]
pub(crate) struct Sheet {
    source: Source,
    columns: HashMap<ColumnRef, usize>,
    rows: HashMap<Uuid, usize>,
}

/// What a formula belongs to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Holder {
    Cell(Place),
    Column(Uuid, ColumnRef),
}

struct Held {
    formula: Formula,
    compiled: Rc<Compiled>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Read {
    Cell(Place),
    /// By a column's formula, in each row the cell of that column.
    This(Uuid, ColumnRef),
    All(Uuid, ColumnRef),
    /// Some range of the table.
    Range(Uuid),
    Table(Uuid),
    Today,
}

/// What is worked out in one go: a cell's formula, or all those of a column, which stands between
/// its cells and the many that may read all of it.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Node {
    Cell(Place),
    Column(Uuid, ColumnRef),
}

impl Sheet {
    fn new(source: Source) -> Self {
        let (columns, rows) = match &source {
            Source::Table(table) => (
                index(table.columns.iter().map(|column| column.column)),
                index(table.rows.iter().map(|row| row.id)),
            ),
            _ => Default::default(),
        };
        Self {
            source,
            columns,
            rows,
        }
    }

    pub fn table(&self) -> Option<&Table> {
        match &self.source {
            Source::Table(table) => Some(table),
            _ => None,
        }
    }

    pub fn column_at(&self, column: ColumnRef) -> Option<usize> {
        self.columns.get(&column).copied()
    }

    pub fn row_at(&self, row: Uuid) -> Option<usize> {
        self.rows.get(&row).copied()
    }

    fn row(&self, row: Uuid) -> Option<&Row> {
        self.table()?.rows.get(self.row_at(row)?)
    }

    /// The columns and the rows, each in order, between two corners: none if one of them is gone.
    fn between(&self, from: &CellPlace, to: &CellPlace) -> Option<[(usize, usize); 2]> {
        let ordered = |a: usize, b: usize| (a.min(b), a.max(b));
        Some([
            ordered(self.column_at(from.column)?, self.column_at(to.column)?),
            ordered(self.row_at(from.row)?, self.row_at(to.row)?),
        ])
    }
}

fn index<K: std::hash::Hash + Eq>(keys: impl Iterator<Item = K>) -> HashMap<K, usize> {
    keys.enumerate().map(|(at, key)| (key, at)).collect()
}

fn reads(compiled: &Compiled, holder: Holder) -> Vec<Read> {
    let mut reads = Vec::new();
    for reference in &compiled.references {
        let (read, table) = match reference {
            Reference::This(column) => match holder {
                Holder::Cell(at) => (Some(Read::Cell(at.beside(*column))), at.table),
                Holder::Column(table, _) => (Some(Read::This(table, *column)), table),
            },
            Reference::All(table, column) => (Some(Read::All(*table, *column)), *table),
            Reference::Cell(table, at) => (Some(Read::Cell(Place::of(*table, at))), *table),
            Reference::Range(table, ..) => (Some(Read::Range(*table)), *table),
            Reference::Choice(table, ..) => (None, *table),
        };
        reads.extend(read.into_iter().chain([Read::Table(table)]));
    }
    reads.extend(compiled.is_of_today.then_some(Read::Today));
    reads
}

impl Holder {
    fn table(self) -> Uuid {
        match self {
            Self::Cell(place) => place.table,
            Self::Column(table, _) => table,
        }
    }
}

impl Book {
    /// Puts a table in the place of what there was of it, and returns the cells whose result,
    /// worked out before, no longer holds.
    pub fn set_table(&mut self, id: Uuid, source: Source) -> Vec<Place> {
        let new = Sheet::new(source);
        let old = self.sheets.insert(id, new).unwrap_or_default();
        let new = &self.sheets[&id];
        let formulas = formulas_of(id, new.table());
        let gone: Vec<Holder> = formulas_of(id, old.table())
            .into_keys()
            .filter(|holder| !formulas.contains_key(holder))
            .collect();
        let same_columns = match (old.table(), new.table()) {
            (Some(old), Some(new)) => {
                let same = |(a, b): (&Column, &Column)| {
                    (a.column, &a.options, &a.formula) == (b.column, &b.options, &b.formula)
                };
                old.columns.len() == new.columns.len()
                    && old.columns.iter().zip(&new.columns).all(same)
            }
            _ => false,
        };
        let mut changed = Vec::new();
        let mut holders = Vec::new();
        if let (true, Some(was), Some(is)) = (same_columns, old.table(), new.table()) {
            let kept = |sheet: &Sheet, row: &Row| sheet.row(row.id).is_some();
            let gone = was.rows.iter().filter(|row| !kept(new, row));
            let came = is.rows.iter().filter(|row| !kept(&old, row));
            for row in gone.chain(came) {
                let columns = is.columns.iter().map(|column| column.column);
                changed.extend(columns.map(|column| place(id, column, row.id)));
            }
            for row in &is.rows {
                if let Some(was) = old.row(row.id) {
                    changed.extend(differing(id, was, row));
                }
            }
            if old.rows != new.rows {
                let columns = is.columns.iter();
                let columns = columns.map(|column| Read::All(id, column.column));
                holders.extend(self.reading(columns.chain([Read::Range(id)])));
            }
        } else {
            holders.extend(self.reading([Read::Table(id)]));
            changed.extend(self.worked.keys().filter(|place| place.table == id));
        }
        for holder in gone {
            self.forget(holder);
        }
        for (holder, formula) in formulas {
            self.hold(holder, formula);
        }
        self.worked_columns.retain(|(table, _)| *table != id);
        self.unwork(changed, holders)
    }

    /// Puts a row in the place of the one with its id, which the table has: one that is new, gone
    /// or elsewhere takes `set_table`. Returns what that does.
    pub fn set_row(&mut self, table: Uuid, row: Row) -> Vec<Place> {
        let Some(sheet) = self.sheets.get_mut(&table) else {
            return Vec::new();
        };
        let at = sheet.row_at(row.id);
        let Source::Table(held) = &mut sheet.source else {
            return Vec::new();
        };
        let Some(held) = at.and_then(|at| held.rows.get_mut(at)) else {
            return Vec::new();
        };
        let changed = differing(table, held, &row);
        *held = row.clone();
        for place in &changed {
            match row.cells.get(&place.column) {
                Some(Cell::Formula(formula)) => self.hold(Holder::Cell(*place), formula.clone()),
                _ => self.forget(Holder::Cell(*place)),
            }
        }
        self.unwork(changed, Vec::new())
    }

    /// Sets what `TODAY` is, in days since 1970-01-01, and returns what `set_table` does.
    pub fn set_today(&mut self, today: i64) -> Vec<Place> {
        if std::mem::replace(&mut self.today, today) == today {
            return Vec::new();
        }
        let holders = self.reading([Read::Today]);
        self.unwork(Vec::new(), holders)
    }

    /// What a cell holds, or its formula comes to.
    pub fn value(&mut self, place: Place) -> Value {
        self.work_out(Node::Cell(place));
        self.worked_out(place)
    }

    /// What `formula` would come to in the cell `place`, which need not be there yet.
    pub fn tried(&mut self, place: Place, formula: &Formula) -> Value {
        let compiled = compile(formula, place.table);
        let expression = match &compiled.expression {
            Ok(expression) => expression,
            Err(error) => return Value::Error(error.clone()),
        };
        let before = self.named(place, &compiled);
        if self.leads_to(&before, place) {
            return Value::Error(Error::Loop);
        }
        for node in before {
            self.work_out(node);
        }
        Evaluator { book: self, place }.lot(expression).single()
    }

    /// Whether one of `nodes` is `place`, or depends on it.
    fn leads_to(&self, nodes: &[Node], place: Place) -> bool {
        let Place { table, column, .. } = place;
        let is_it = |node: &Node| match node {
            Node::Cell(held) => *held == place,
            Node::Column(held, of) => (*held, *of) == (table, column),
        };
        let reads = [
            Read::Cell(place),
            Read::This(table, column),
            Read::All(table, column),
            Read::Range(table),
        ];
        // What nothing reads, nothing but the formula itself leads to.
        if !reads.iter().any(|read| self.readers.contains_key(read)) {
            return nodes.iter().any(is_it);
        }
        let mut next = nodes.to_vec();
        let mut seen: HashSet<Node> = next.iter().copied().collect();
        while let Some(node) = next.pop() {
            if is_it(&node) {
                return true;
            }
            let before = self.precedents(node).into_iter();
            next.extend(before.filter(|node| seen.insert(*node)));
        }
        false
    }

    fn reading(&self, reads: impl IntoIterator<Item = Read>) -> Vec<Holder> {
        let holders = reads.into_iter().filter_map(|read| self.readers.get(&read));
        holders.flatten().copied().collect()
    }

    fn hold(&mut self, holder: Holder, formula: Formula) {
        let held = self.formulas.get(&holder);
        if held.is_some_and(|held| held.formula == formula) {
            return;
        }
        self.forget(holder);
        let compiled = Rc::new(compile(&formula, holder.table()));
        for read in reads(&compiled, holder) {
            self.readers.entry(read).or_default().insert(holder);
        }
        self.formulas.insert(holder, Held { formula, compiled });
    }

    fn forget(&mut self, holder: Holder) {
        let Some(held) = self.formulas.remove(&holder) else {
            return;
        };
        for read in reads(&held.compiled, holder) {
            if let Some(readers) = self.readers.get_mut(&read) {
                readers.remove(&holder);
                if readers.is_empty() {
                    self.readers.remove(&read);
                }
            }
        }
    }

    /// Forgets the results that depend on `changed`, and those of `holders` with what depends on
    /// them, and returns them. What is not worked out has nothing that depends on it and is.
    fn unwork(&mut self, changed: Vec<Place>, holders: Vec<Holder>) -> Vec<Place> {
        let mut dropped = Vec::new();
        let mut next = Vec::new();
        for place in changed {
            if self.worked.remove(&place).is_some() {
                dropped.push(place);
            }
            next.push(place);
        }
        for holder in holders {
            for place in self.places(holder) {
                self.unwork_one(place, &mut next, &mut dropped);
            }
        }
        // Whoever reads all of a column is unworked at once, and never again here. A range is left
        // out from when it is, so that many changed cells don't each go through all of them.
        let mut columns = HashSet::new();
        let mut ranges: HashMap<Uuid, Vec<Place>> = HashMap::new();
        while let Some(place) = next.pop() {
            let Place { table, column, .. } = place;
            self.worked_columns.remove(&(table, column));
            for holder in self.reading([Read::This(table, column)]) {
                if let Holder::Column(_, reading) = holder {
                    let reader = place.beside(reading);
                    if self.holder(reader) == Some(holder) {
                        self.unwork_one(reader, &mut next, &mut dropped);
                    }
                }
            }
            let mut holders = self.reading([Read::Cell(place)]);
            if columns.insert((table, column)) {
                holders.extend(self.reading([Read::All(table, column)]));
            }
            for holder in holders {
                for reader in self.places(holder) {
                    self.unwork_one(reader, &mut next, &mut dropped);
                }
            }
            let readers = ranges.entry(table).or_insert_with(|| {
                let holders = self.reading([Read::Range(table)]);
                holders
                    .into_iter()
                    .flat_map(|one| self.places(one))
                    .collect()
            });
            let (reading, others) = std::mem::take(readers)
                .into_iter()
                .filter(|reader| self.worked.contains_key(reader))
                .partition::<Vec<Place>, _>(|reader| self.reads_in_range(*reader, place));
            *readers = others;
            for reader in reading {
                self.unwork_one(reader, &mut next, &mut dropped);
            }
        }
        dropped
    }

    fn unwork_one(&mut self, place: Place, next: &mut Vec<Place>, dropped: &mut Vec<Place>) {
        if self.worked.remove(&place).is_some() {
            next.push(place);
            dropped.push(place);
        }
    }

    fn reads_in_range(&self, reader: Place, place: Place) -> bool {
        let (Some(compiled), Some(sheet)) = (self.compiled(reader), self.sheets.get(&place.table))
        else {
            return false;
        };
        let (Some(column), Some(row)) = (sheet.column_at(place.column), sheet.row_at(place.row))
        else {
            return false;
        };
        compiled.references.iter().any(|reference| {
            let Reference::Range(table, from, to) = reference else {
                return false;
            };
            let between = sheet.between(from, to).filter(|_| *table == place.table);
            between.is_some_and(|[columns, rows]| {
                (columns.0..=columns.1).contains(&column) && (rows.0..=rows.1).contains(&row)
            })
        })
    }

    /// The cells a formula is worked out for.
    fn places(&self, holder: Holder) -> Vec<Place> {
        match holder {
            Holder::Cell(place) => vec![place],
            Holder::Column(table, column) => {
                let places = self.column_places(table, column).unwrap_or_default();
                let places = places.into_iter();
                places
                    .filter(|place| self.holder(*place) == Some(holder))
                    .collect()
            }
        }
    }

    /// What the cell is worked out from: its own formula before its column's, and none where it
    /// holds a value.
    fn holder(&self, place: Place) -> Option<Holder> {
        let sheet = self.sheets.get(&place.table)?;
        match sheet.row(place.row)?.cells.get(&place.column) {
            Some(Cell::Formula(_)) => Some(Holder::Cell(place)),
            Some(Cell::Value(_)) => None,
            None => {
                let holder = Holder::Column(place.table, place.column);
                self.formulas.contains_key(&holder).then_some(holder)
            }
        }
    }

    fn compiled(&self, place: Place) -> Option<Rc<Compiled>> {
        let held = self.formulas.get(&self.holder(place)?)?;
        Some(held.compiled.clone())
    }

    pub(crate) fn sheets(&self) -> impl Iterator<Item = (Uuid, &Sheet)> {
        self.sheets.iter().map(|(id, sheet)| (*id, sheet))
    }

    pub(crate) fn sheet(&self, table: Uuid) -> Result<(&Sheet, &Table), Error> {
        match self.sheets.get(&table) {
            None => Err(Error::Loading),
            Some(sheet) => match &sheet.source {
                Source::Loading => Err(Error::Loading),
                Source::Denied => Err(Error::Denied),
                Source::Gone => Err(Error::Gone(Gone::Table)),
                Source::Table(table) => Ok((sheet, table)),
            },
        }
    }

    pub(crate) fn column_places(
        &self,
        table: Uuid,
        column: ColumnRef,
    ) -> Result<Vec<Place>, Error> {
        let (sheet, held) = self.sheet(table)?;
        if sheet.column_at(column).is_none() {
            return Err(Error::Gone(Gone::Column));
        }
        let rows = held.rows.iter();
        Ok(rows.map(|row| place(table, column, row.id)).collect())
    }

    pub(crate) fn range_places(
        &self,
        table: Uuid,
        from: &CellPlace,
        to: &CellPlace,
    ) -> Result<Vec<Place>, Error> {
        let (sheet, held) = self.sheet(table)?;
        let Some([columns, rows]) = sheet.between(from, to) else {
            let column = |at: &CellPlace| sheet.column_at(at.column).is_some();
            return Err(Error::Gone(match column(from) && column(to) {
                true => Gone::Row,
                false => Gone::Column,
            }));
        };
        let columns = &held.columns[columns.0..=columns.1];
        let rows = held.rows[rows.0..=rows.1].iter();
        let places = rows.flat_map(|row| {
            let columns = columns.iter();
            columns.map(|column| place(table, column.column, row.id))
        });
        Ok(places.collect())
    }

    pub(crate) fn choice(
        &self,
        table: Uuid,
        column: ColumnRef,
        option: Uuid,
    ) -> Result<String, Error> {
        let (sheet, held) = self.sheet(table)?;
        let at = sheet.column_at(column);
        let at = at.ok_or(Error::Gone(Gone::Column))?;
        let mut options = held.columns[at].options.iter();
        let option = options.find(|(id, _)| *id == option);
        option
            .map(|(_, name)| name.clone())
            .ok_or(Error::Gone(Gone::Choice))
    }

    pub(crate) fn today(&self) -> i64 {
        self.today
    }

    /// What a cell holds, whose formula, if it has one, is worked out.
    pub(crate) fn worked_out(&self, place: Place) -> Value {
        if let Some(value) = self.worked.get(&place) {
            return value.clone();
        }
        let (sheet, table) = match self.sheet(place.table) {
            Ok(held) => held,
            Err(error) => return Value::Error(error),
        };
        if sheet.column_at(place.column).is_none() {
            return Value::Error(Error::Gone(Gone::Column));
        }
        let Some(row) = sheet.row_at(place.row) else {
            return Value::Error(Error::Gone(Gone::Row));
        };
        match table.rows[row].cells.get(&place.column) {
            Some(Cell::Value(value)) => value.clone(),
            _ => Value::Blank,
        }
    }

    /// What the cell of `column` in the row of `own` holds: nothing in a row that is not there yet
    /// (`tried`).
    pub(crate) fn beside(&self, own: Place, column: ColumnRef) -> Value {
        let sheet = self.sheet(own.table);
        match sheet.is_ok_and(|(sheet, _)| sheet.row_at(own.row).is_none()) {
            true => Value::Blank,
            false => self.worked_out(own.beside(column)),
        }
    }

    pub(crate) fn all_worked_out(&self, places: Vec<Place>) -> crate::evaluate::Lot {
        let values = places.into_iter().map(|place| self.worked_out(place));
        crate::evaluate::Lot::Many(values.collect())
    }

    fn is_left(&self, node: Node) -> bool {
        match node {
            Node::Cell(place) => !self.worked.contains_key(&place) && self.holder(place).is_some(),
            Node::Column(table, column) => !self.worked_columns.contains(&(table, column)),
        }
    }

    /// What has to be worked out yet before `node`.
    fn before(&self, node: Node) -> Vec<Node> {
        let mut nodes = self.precedents(node);
        nodes.retain(|node| self.is_left(*node));
        nodes
    }

    /// What `node` depends on, whether or not its result comes to need it: that, and so whether it
    /// depends on itself, is the same whatever the values.
    fn precedents(&self, node: Node) -> Vec<Node> {
        match node {
            Node::Cell(own) => match self.compiled(own) {
                Some(compiled) => self.named(own, &compiled),
                None => Vec::new(),
            },
            Node::Column(table, column) => {
                let places = self.column_places(table, column).unwrap_or_default();
                places.into_iter().map(Node::Cell).collect()
            }
        }
    }

    /// What the formula names in the cell `own`.
    fn named(&self, own: Place, compiled: &Compiled) -> Vec<Node> {
        let mut nodes = Vec::new();
        for reference in &compiled.references {
            match reference {
                Reference::This(column) => nodes.push(Node::Cell(own.beside(*column))),
                Reference::All(table, column) => nodes.push(Node::Column(*table, *column)),
                Reference::Cell(table, at) => nodes.push(Node::Cell(Place::of(*table, at))),
                Reference::Range(table, from, to) => {
                    let places = self.range_places(*table, from, to).unwrap_or_default();
                    nodes.extend(places.into_iter().map(Node::Cell));
                }
                Reference::Choice(..) => {}
            }
        }
        nodes
    }

    /// Works out `start` and all it depends on, each after what it depends on itself. Cells that
    /// depend on one another come up together (Tarjan's strongly connected components), and each of
    /// those is a `Loop`. Nothing here recurses, as a column may be one long chain.
    fn work_out(&mut self, start: Node) {
        struct Visit {
            node: Node,
            before: Vec<Node>,
            /// When it was first seen, and the earliest still open that it leads to.
            seen: usize,
            earliest: usize,
            reads_itself: bool,
        }
        if !self.is_left(start) {
            return;
        }
        let mut seen: HashMap<Node, usize> = HashMap::new();
        let mut open: Vec<Node> = Vec::new();
        let mut visits: Vec<Visit> = Vec::new();
        let mut entering = Some(start);
        loop {
            if let Some(node) = entering.take() {
                let at = seen.len();
                seen.insert(node, at);
                open.push(node);
                visits.push(Visit {
                    node,
                    before: self.before(node),
                    seen: at,
                    earliest: at,
                    reads_itself: false,
                });
            }
            let Some(visit) = visits.last_mut() else {
                return;
            };
            if let Some(next) = visit.before.pop() {
                visit.reads_itself |= next == visit.node;
                match seen.get(&next) {
                    None => entering = Some(next),
                    // One that is worked out by now is not open any more.
                    Some(at) if self.is_left(next) => visit.earliest = visit.earliest.min(*at),
                    Some(_) => {}
                }
                continue;
            }
            let Some(Visit {
                node,
                seen: at,
                earliest,
                reads_itself,
                ..
            }) = visits.pop()
            else {
                return;
            };
            if let Some(reader) = visits.last_mut() {
                reader.earliest = reader.earliest.min(earliest);
            }
            if earliest != at {
                continue;
            }
            let first = open.iter().rposition(|held| *held == node);
            let together = open.split_off(first.unwrap_or_default());
            let is_loop = together.len() > 1 || reads_itself;
            for node in together {
                self.finish(node, is_loop);
            }
        }
    }

    fn finish(&mut self, node: Node, is_loop: bool) {
        let place = match node {
            Node::Cell(place) => place,
            Node::Column(table, column) => {
                self.worked_columns.insert((table, column));
                return;
            }
        };
        let value = match self.compiled(place).as_deref() {
            _ if is_loop => Value::Error(Error::Loop),
            Some(Compiled {
                expression: Ok(expression),
                ..
            }) => Evaluator { book: self, place }.lot(expression).single(),
            Some(Compiled {
                expression: Err(error),
                ..
            }) => Value::Error(error.clone()),
            None => return,
        };
        self.worked.insert(place, value);
    }
}

fn place(table: Uuid, column: ColumnRef, row: Uuid) -> Place {
    Place { table, column, row }
}

fn differing(table: Uuid, old: &Row, new: &Row) -> Vec<Place> {
    let columns: HashSet<&ColumnRef> = old.cells.keys().chain(new.cells.keys()).collect();
    let differing = columns
        .into_iter()
        .filter(|column| old.cells.get(column) != new.cells.get(column));
    differing
        .map(|column| place(table, *column, new.id))
        .collect()
}

fn formulas_of(id: Uuid, table: Option<&Table>) -> HashMap<Holder, Formula> {
    let Some(table) = table else {
        return HashMap::new();
    };
    let columns = table.columns.iter().filter_map(|column| {
        let formula = column.formula.clone()?;
        Some((Holder::Column(id, column.column), formula))
    });
    let cells = table.rows.iter().flat_map(|row| {
        row.cells.iter().filter_map(|(column, cell)| match cell {
            Cell::Formula(formula) => {
                Some((Holder::Cell(place(id, *column, row.id)), formula.clone()))
            }
            Cell::Value(_) => None,
        })
    });
    columns.chain(cells).collect()
}
