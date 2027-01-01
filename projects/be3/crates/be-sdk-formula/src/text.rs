use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use be_block_model::BlockRef;
use be_type_database::database_view::ColumnRef;
use be_type_database::formula::{
    CellPlace, ColumnWritten, Formula, FormulaCell, FormulaChoice, FormulaColumn, FormulaPiece,
    FormulaRange, FormulaRows,
};
use uuid::Uuid;

use crate::book::{Book, Cell, Sheet, Table};
use crate::function::{Function, Takes};
use crate::token::{Part, Token, Word, tokens};
use crate::value::{Error, Gone, Value, same_name};

/// How far past the end of a table a formula may name a row, which is then made.
pub const MAX_ROWS_MADE: usize = 1000;

/// What was typed, read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed {
    pub formula: Formula,
    /// How many rows a table has to have before the formula can name what it does, where it names
    /// one past the end. Make those, put the table in the book and read the formula again: until
    /// then what names them is a text, and an error.
    pub needs: BTreeMap<Uuid, usize>,
    /// The parts of what was typed that are references, or look like some and name nothing.
    pub spans: Vec<Span>,
    /// Whether a column of the formula's own table would be all its rows where the text ends.
    pub is_many: bool,
}

/// A formula with today's names, as it can be read again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub text: String,
    /// The parts of the text that are, or look like, references, in order.
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub at: Range<usize>,
    pub kind: SpanKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpanKind {
    /// It names something, which this is the piece of (`Formula::pieces`).
    Reference(usize),
    /// What it names is gone, or this person can't see it. Reading the text again drops what it
    /// was.
    Lost(usize),
    /// A word or a function that names nothing. It must not look like a reference, even where
    /// something goes by that name now.
    Unknown,
}

/// The names of tables or columns, no two the same: those after the first get a number.
pub(crate) fn distinct(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let names: Vec<String> = names.into_iter().collect();
    let mut taken: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let mut first = HashSet::new();
    let numbered = names.into_iter().map(|name| {
        if first.insert(name.to_lowercase()) {
            return name;
        }
        let mut numbers = 2..;
        loop {
            let other = format!("{name} ({})", numbers.next().unwrap_or_default());
            if taken.insert(other.to_lowercase()) {
                return other;
            }
        }
    });
    numbered.collect()
}

pub(crate) fn named(name: &str, otherwise: &str) -> String {
    match name.trim() {
        "" => otherwise.to_owned(),
        name => name.to_owned(),
    }
}

pub(crate) fn column_names(table: &Table) -> Vec<String> {
    let columns = table.columns.iter();
    distinct(columns.map(|column| named(&column.name, "Column")))
}

/// What a column is called by its place, counted from 0: `A`, and after `Z` `AA`.
pub fn letters(column: usize) -> String {
    let last = char::from(b'A' + (column % 26) as u8);
    match column / 26 {
        0 => last.to_string(),
        more => letters(more - 1) + &last.to_string(),
    }
}

/// The column, counted from 0, and whether it has a `$`.
fn read_letters(text: &str) -> Option<(usize, bool)> {
    let fixed = text.starts_with('$');
    let text = text.strip_prefix('$').unwrap_or(text);
    let plain = text.bytes().all(|byte| byte.is_ascii_alphabetic());
    if !plain || !(1..=3).contains(&text.len()) {
        return None;
    }
    let digits = text.bytes().map(|byte| byte.to_ascii_uppercase() - b'A');
    let column = digits.fold(0, |column, digit| column * 26 + usize::from(digit) + 1);
    Some((column - 1, fixed))
}

/// The column and the row of an `A1`, counted from 0, and whether each has a `$`.
fn read_a1(text: &str) -> Option<[(usize, bool); 2]> {
    let digits = text.trim_end_matches(|character: char| character.is_ascii_digit());
    let (column, fixed) = match digits.strip_suffix('$') {
        Some(column) => (column, true),
        None => (digits, false),
    };
    let row: usize = text[digits.len()..].parse().ok()?;
    Some([read_letters(column)?, (row.checked_sub(1)?, fixed)])
}

fn a1(sheet: &Sheet, at: &CellPlace) -> Result<String, Error> {
    let column = sheet.column_at(at.column);
    let column = column.ok_or(Error::Gone(Gone::Column))?;
    let row = sheet.row_at(at.row).ok_or(Error::Gone(Gone::Row))?;
    let sign = |fixed: bool| if fixed { "$" } else { "" };
    Ok(format!(
        "{}{}{}{}",
        sign(at.column_fixed),
        letters(column),
        sign(at.row_fixed),
        row + 1
    ))
}

/// A name as it is typed: in brackets unless it reads as one word, and as nothing else.
pub(crate) fn quoted(name: &str) -> String {
    let is_word = match &tokens(name)[..] {
        [(Token::Word(word), _)] => {
            matches!(&word.parts[..], [part] if !part.quoted && !name.contains('$'))
                && word.to.is_none()
        }
        _ => false,
    };
    match is_word && read_a1(name).is_none() {
        true => name.to_owned(),
        false => format!("[{}]", name.replace(']', "]]")),
    }
}

/// The column of titles and that of values of a table that only names values, whose cells go by
/// their row's title.
pub(crate) fn named_values(table: &Table) -> Option<[ColumnRef; 2]> {
    match &table.columns[..] {
        [title, value] => Some([title.column, value.column]),
        _ => None,
    }
}

fn row_titled(table: &Table, name: &str) -> Option<FormulaCell> {
    let [title, value] = named_values(table)?;
    let row = table.rows.iter().find(|row| match row.cells.get(&title) {
        Some(Cell::Value(Value::Text(text))) => same_name(text.trim(), name),
        _ => false,
    })?;
    Some(FormulaCell {
        table: None,
        at: CellPlace {
            column: value,
            row: row.id,
            column_fixed: false,
            row_fixed: false,
        },
        named: true,
    })
}

/// What stands around an argument, so that a column of the formula's own table can be read as this
/// row or all of them.
#[derive(Clone, Copy)]
struct Call {
    function: Option<Function>,
    argument: usize,
    many: bool,
}

impl Call {
    fn argument(&self, outer: bool) -> bool {
        let takes = match self.function {
            Some(function) => function.takes(self.argument).unwrap_or(Takes::Either),
            None => Takes::Either,
        };
        match takes {
            Takes::Many => true,
            Takes::One => false,
            Takes::Either => outer,
        }
    }
}

#[derive(Default)]
struct Written {
    pieces: Vec<FormulaPiece>,
    /// Whether an operand that would run into the next stands last.
    after_operand: bool,
}

impl Written {
    fn text(&mut self, text: &str) {
        match self.pieces.last_mut() {
            _ if text.is_empty() => {}
            Some(FormulaPiece::Text(held)) => held.push_str(text),
            _ => self.pieces.push(FormulaPiece::Text(text.to_owned())),
        }
    }

    /// Two operands beside each other are an error, and stay two.
    fn apart(&mut self, is_operand: bool) {
        if self.after_operand && is_operand {
            self.text(" ");
        }
        self.after_operand = is_operand;
    }

    fn formula(self) -> Formula {
        Formula {
            pieces: self.pieces,
            ..Formula::default()
        }
    }
}

enum Found {
    Piece(FormulaPiece),
    /// A table has to have that many rows first.
    Needs(Uuid, usize),
    Nothing,
}

impl Book {
    /// Every table there is, and what it goes by.
    pub(crate) fn table_names(&self) -> Vec<(Uuid, String)> {
        let tables = self.sheets();
        let tables = tables.filter_map(|(id, sheet)| Some((id, &sheet.table()?.name)));
        let mut tables: Vec<(Uuid, String)> = tables
            .map(|(id, name)| (id, named(name, "Table")))
            .collect();
        tables.sort_by_key(|(id, _)| *id);
        let (ids, names): (Vec<Uuid>, Vec<String>) = tables.into_iter().unzip();
        ids.into_iter().zip(distinct(names)).collect()
    }

    /// Reads a formula typed in the table `own`, without the `=` before it. A word that names
    /// something in the tables of the book becomes a reference, and any other stays a word for
    /// good, so every table that may be named has to be there.
    pub fn read(&self, own: Uuid, typed: &str) -> Typed {
        let tables = self.table_names();
        let mut written = Written::default();
        let mut needs = BTreeMap::new();
        let mut spans = Vec::new();
        let mut calls: Vec<Call> = Vec::new();
        let mut called = None;
        for (token, at) in tokens(typed) {
            let text = &typed[at.clone()];
            written.apart(matches!(
                token,
                Token::Number(_)
                    | Token::Text(_)
                    | Token::Bool(_)
                    | Token::Function(_)
                    | Token::Word(_)
                    | Token::Gone
            ));
            let many = calls.last().is_some_and(|call| call.many);
            match &token {
                // A line break in it, too: a formula is one line.
                Token::Space => written.text(" "),
                Token::Number(_) => written.text(&text.to_lowercase()),
                Token::Bool(held) => written.text(&Value::Bool(*held).text()),
                Token::Function(name) => {
                    written.text(name);
                    if Function::named(name).is_none() {
                        let kind = SpanKind::Unknown;
                        spans.push(Span { at, kind });
                    }
                }
                Token::Operator(operator) => written.text(operator.text()),
                Token::Comma => written.text(","),
                Token::Text(_)
                | Token::Percent
                | Token::Open
                | Token::Close
                | Token::Gone
                | Token::Unclosed
                | Token::Bad => written.text(text),
                Token::Word(word) => match self.find(own, &tables, word, many) {
                    Found::Piece(piece) => {
                        let kind = SpanKind::Reference(written.pieces.len());
                        spans.push(Span { at, kind });
                        written.pieces.push(piece);
                    }
                    Found::Needs(table, rows) => {
                        let needed = needs.entry(table).or_insert(rows);
                        *needed = rows.max(*needed);
                        written.text(text);
                    }
                    Found::Nothing => {
                        let kind = SpanKind::Unknown;
                        spans.push(Span { at, kind });
                        written.text(text);
                    }
                },
            }
            match &token {
                Token::Open => {
                    let mut call = Call {
                        function: called,
                        argument: 0,
                        many: false,
                    };
                    call.many = call.argument(many);
                    calls.push(call);
                }
                Token::Close => {
                    calls.pop();
                }
                Token::Comma => {
                    let outer = calls.len().checked_sub(2).map(|outer| calls[outer].many);
                    if let Some(call) = calls.last_mut() {
                        call.argument += 1;
                        call.many = call.argument(outer.unwrap_or_default());
                    }
                }
                _ => {}
            }
            called = match &token {
                Token::Function(name) => Function::named(name),
                Token::Space => called,
                _ => None,
            };
        }
        Typed {
            formula: written.formula(),
            needs,
            spans,
            is_many: calls.last().is_some_and(|call| call.many),
        }
    }

    fn find(&self, own: Uuid, tables: &[(Uuid, String)], word: &Word, many: bool) -> Found {
        let to = word.to.as_deref();
        if let [first, rest @ ..] = &word.parts[..]
            && !rest.is_empty()
            && let Some((table, _)) = tables.iter().find(|(_, name)| same_name(name, &first.name))
        {
            let found = self.find_in(*table, own, rest, to, many, true);
            if !matches!(found, Found::Nothing) {
                return found;
            }
        }
        self.find_in(own, own, &word.parts, to, many, false)
    }

    fn find_in(
        &self,
        table: Uuid,
        own: Uuid,
        parts: &[Part],
        to: Option<&str>,
        many: bool,
        is_named: bool,
    ) -> Found {
        let Ok((_, held)) = self.sheet(table) else {
            return Found::Nothing;
        };
        let other = (table != own).then_some(BlockRef(table));
        let names = column_names(held);
        let column = |part: &Part| {
            let at = names.iter().position(|name| same_name(name, &part.name));
            at.map(|at| &held.columns[at])
        };
        let of_column = |column: ColumnRef, written: ColumnWritten| {
            Found::Piece(FormulaPiece::Column(FormulaColumn {
                table: other,
                column,
                rows: match many || other.is_some() {
                    true => FormulaRows::All,
                    false => FormulaRows::This,
                },
                written,
            }))
        };
        let part = match (parts, to) {
            ([first, option], None) => {
                let Some(column) = column(first) else {
                    return Found::Nothing;
                };
                let names = distinct(column.options.iter().map(|(_, name)| named(name, "Choice")));
                let at = names.iter().position(|name| same_name(name, &option.name));
                return match at {
                    Some(at) => Found::Piece(FormulaPiece::Choice(FormulaChoice {
                        table: other,
                        column: column.column,
                        option: column.options[at].0,
                    })),
                    None => Found::Nothing,
                };
            }
            ([part], _) => part,
            _ => return Found::Nothing,
        };
        if to.is_none() {
            if let Some(column) = column(part) {
                return of_column(column.column, ColumnWritten::Name);
            }
            let titled = row_titled(held, &part.name).filter(|_| is_named);
            if let Some(mut cell) = titled {
                cell.table = other;
                return Found::Piece(FormulaPiece::Cell(cell));
            }
        }
        if part.quoted {
            return Found::Nothing;
        }
        let letter = read_letters(&part.name);
        if let (Some((at, fixed)), Some(end)) = (letter, to.and_then(read_letters)) {
            return match held.columns.get(at) {
                Some(column) if end == (at, fixed) => of_column(
                    column.column,
                    match fixed {
                        true => ColumnWritten::FixedLetter,
                        false => ColumnWritten::Letter,
                    },
                ),
                _ => Found::Nothing,
            };
        }
        let corners = match (read_a1(&part.name), to.map(read_a1)) {
            (Some(at), None) => vec![at],
            (Some(from), Some(Some(to))) => vec![from, to],
            _ => return Found::Nothing,
        };
        let exist = |corner: &[(usize, bool); 2]| corner[0].0 < held.columns.len();
        if !corners.iter().all(exist) {
            return Found::Nothing;
        }
        let rows = corners.iter().map(|[_, (row, _)]| row.saturating_add(1));
        let rows = rows.max().unwrap_or_default();
        if rows > held.rows.len() {
            return match rows - held.rows.len() > MAX_ROWS_MADE {
                true => Found::Nothing,
                false => Found::Needs(table, rows),
            };
        }
        let places = corners.iter().map(|[column, row]| CellPlace {
            column: held.columns[column.0].column,
            row: held.rows[row.0].id,
            column_fixed: column.1,
            row_fixed: row.1,
        });
        Found::Piece(match &places.collect::<Vec<_>>()[..] {
            [from, to] => FormulaPiece::Range(FormulaRange {
                table: other,
                from: *from,
                to: *to,
            }),
            [at, ..] => FormulaPiece::Cell(FormulaCell {
                table: other,
                at: *at,
                named: false,
            }),
            [] => return Found::Nothing,
        })
    }

    /// The formula of a cell of the table `own` as it reads now, without the `=` before it.
    pub fn show(&self, own: Uuid, formula: &Formula) -> Shown {
        let tables = self.table_names();
        let mut shown = Shown::default();
        for (index, piece) in formula.pieces.iter().enumerate() {
            let start = shown.text.len();
            if let FormulaPiece::Text(text) = piece {
                let unknown = tokens(text).into_iter().filter(|(token, _)| match token {
                    Token::Word(_) => true,
                    Token::Function(name) => Function::named(name).is_none(),
                    _ => false,
                });
                shown.spans.extend(unknown.map(|(_, at)| Span {
                    at: start + at.start..start + at.end,
                    kind: SpanKind::Unknown,
                }));
                shown.text.push_str(text);
                continue;
            }
            let (text, kind) = match self.name(own, &tables, piece) {
                Ok(text) => (text, SpanKind::Reference(index)),
                Err(error) => (error.code().to_owned(), SpanKind::Lost(index)),
            };
            shown.text.push_str(&text);
            shown.spans.push(Span {
                at: start..shown.text.len(),
                kind,
            });
        }
        shown
    }

    /// What a reference reads as: the shortest that is read as the same again.
    fn name(
        &self,
        own: Uuid,
        tables: &[(Uuid, String)],
        piece: &FormulaPiece,
    ) -> Result<String, Error> {
        let table = piece.table().unwrap_or(own);
        let (sheet, held) = self.sheet(table)?;
        let names = column_names(held);
        let place = |column: ColumnRef| {
            let at = sheet.column_at(column);
            at.ok_or(Error::Gone(Gone::Column))
        };
        let mut names_tried = Vec::new();
        match piece {
            FormulaPiece::Text(text) => return Ok(text.clone()),
            FormulaPiece::Column(column) => {
                let at = place(column.column)?;
                names_tried.push(match column.written {
                    ColumnWritten::Name => quoted(&names[at]),
                    ColumnWritten::Letter => format!("{0}:{0}", letters(at)),
                    ColumnWritten::FixedLetter => format!("${0}:${0}", letters(at)),
                });
            }
            FormulaPiece::Cell(cell) => {
                let a1 = a1(sheet, &cell.at)?;
                let titled = named_values(held).filter(|_| cell.named);
                let title = titled.and_then(|[title, _]| {
                    let row = &held.rows[sheet.row_at(cell.at.row)?];
                    match row.cells.get(&title)? {
                        Cell::Value(Value::Text(text)) => Some(quoted(text.trim())),
                        _ => None,
                    }
                });
                names_tried.extend(title.into_iter().chain([a1]));
            }
            FormulaPiece::Range(range) => {
                let corners = (a1(sheet, &range.from)?, a1(sheet, &range.to)?);
                names_tried.push(format!("{}:{}", corners.0, corners.1));
            }
            FormulaPiece::Choice(choice) => {
                let at = place(choice.column)?;
                let options = &held.columns[at].options;
                let option = options.iter().position(|(id, _)| *id == choice.option);
                let option = option.ok_or(Error::Gone(Gone::Choice))?;
                let called = distinct(options.iter().map(|(_, name)| named(name, "Choice")));
                names_tried.push(format!(
                    "{}.{}",
                    quoted(&names[at]),
                    quoted(&called[option])
                ));
            }
        }
        let table = tables.iter().find(|(id, _)| *id == table);
        let prefix = table.map_or_else(String::new, |(_, name)| quoted(name) + ".");
        let bare = names_tried.iter().filter(|_| piece.table().is_none());
        let bare: Vec<String> = bare.cloned().collect();
        let prefixed = names_tried.iter().map(|name| format!("{prefix}{name}"));
        let mut all: Vec<String> = bare.into_iter().chain(prefixed).collect();
        let same = all
            .iter()
            .position(|text| self.reads_as(own, tables, text, piece));
        // A cell that went by a title which now names another, or none, goes by its `A1`.
        let chosen = same.unwrap_or(match piece {
            FormulaPiece::Cell(FormulaCell { table: None, .. }) => names_tried.len() - 1,
            _ => all.len() - 1,
        });
        Ok(all.swap_remove(chosen))
    }

    fn reads_as(
        &self,
        own: Uuid,
        tables: &[(Uuid, String)],
        text: &str,
        piece: &FormulaPiece,
    ) -> bool {
        let many = matches!(piece, FormulaPiece::Column(column) if column.rows == FormulaRows::All);
        match &tokens(text)[..] {
            [(Token::Word(word), _)] => match self.find(own, tables, word, many) {
                Found::Piece(found) => found == *piece,
                _ => false,
            },
            _ => false,
        }
    }

    /// The formula of a cell of the table `own` as a copy of it has it, `columns` and `rows` away
    /// in the same table: what was typed as A1, and has no `$`, moves as far. What that takes past
    /// the edge is an error.
    pub fn copied(&self, own: Uuid, formula: &Formula, columns: isize, rows: isize) -> Formula {
        let mut written = Written::default();
        for piece in &formula.pieces {
            match self.moved(own, piece, columns, rows) {
                Some(FormulaPiece::Text(text)) => written.text(&text),
                Some(piece) => written.pieces.push(piece),
                None => written.text(Error::Gone(Gone::Word).code()),
            }
        }
        Formula {
            rest: formula.rest.clone(),
            ..written.formula()
        }
    }

    fn moved(
        &self,
        own: Uuid,
        piece: &FormulaPiece,
        columns: isize,
        rows: isize,
    ) -> Option<FormulaPiece> {
        let Ok((sheet, held)) = self.sheet(piece.table().unwrap_or(own)) else {
            return Some(piece.clone());
        };
        // What is gone stays as it is, so that it says so.
        let column = |from: ColumnRef, fixed: bool| match sheet.column_at(from) {
            Some(at) if !fixed => {
                let to = held.columns.get(at.checked_add_signed(columns)?)?;
                Some(to.column)
            }
            _ => Some(from),
        };
        let place = |at: &CellPlace| {
            let row = match sheet.row_at(at.row) {
                Some(from) if !at.row_fixed => held.rows.get(from.checked_add_signed(rows)?)?.id,
                _ => at.row,
            };
            Some(CellPlace {
                column: column(at.column, at.column_fixed)?,
                row,
                ..*at
            })
        };
        Some(match piece {
            FormulaPiece::Column(held) => FormulaPiece::Column(FormulaColumn {
                column: column(held.column, held.written != ColumnWritten::Letter)?,
                ..*held
            }),
            FormulaPiece::Cell(cell) if !cell.named => FormulaPiece::Cell(FormulaCell {
                at: place(&cell.at)?,
                ..*cell
            }),
            FormulaPiece::Range(range) => FormulaPiece::Range(FormulaRange {
                from: place(&range.from)?,
                to: place(&range.to)?,
                ..*range
            }),
            FormulaPiece::Text(_) | FormulaPiece::Cell(_) | FormulaPiece::Choice(_) => {
                piece.clone()
            }
        })
    }

    /// The formula of a cell of the table `own`, which `is_going` says rows and columns are about to
    /// be deleted from, with each corner of a range in it that goes moved to the nearest that stays
    /// inside the range: none if nothing of it moves. A range that goes whole still names what went,
    /// and is an error from then on.
    pub fn without(
        &self,
        own: Uuid,
        formula: &Formula,
        is_going: impl Fn(Going) -> bool,
    ) -> Option<Formula> {
        let (sheet, held) = self.sheet(own).ok()?;
        let mut formula = formula.clone();
        let mut is_moved = false;
        for piece in &mut formula.pieces {
            let FormulaPiece::Range(FormulaRange {
                table: None,
                from,
                to,
            }) = piece
            else {
                continue;
            };
            let columns = sheet.column_at(from.column).zip(sheet.column_at(to.column));
            let rows = sheet.row_at(from.row).zip(sheet.row_at(to.row));
            let column = |at: usize| held.columns[at].column;
            let row = |at: usize| held.rows[at].id;
            let columns = columns
                .and_then(|columns| closed_up(columns, |at| !is_going(Going::Column(column(at)))));
            let rows = rows.and_then(|rows| closed_up(rows, |at| !is_going(Going::Row(row(at)))));
            let was = (*from, *to);
            if let Some(columns) = columns {
                (from.column, to.column) = (column(columns.0), column(columns.1));
            }
            if let Some(rows) = rows {
                (from.row, to.row) = (row(rows.0), row(rows.1));
            }
            is_moved |= was != (*from, *to);
        }
        is_moved.then_some(formula)
    }
}

/// What is about to be deleted from a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Going {
    Column(ColumnRef),
    Row(Uuid),
}

/// The outermost of what stays between `from` and `to`, whichever comes first.
fn closed_up((from, to): (usize, usize), stays: impl Fn(usize) -> bool) -> Option<(usize, usize)> {
    let (low, high) = (from.min(to), from.max(to));
    let first = (low..=high).find(|at| stays(*at))?;
    let last = (low..=high).rev().find(|at| stays(*at))?;
    Some(match from <= to {
        true => (first, last),
        false => (last, first),
    })
}
