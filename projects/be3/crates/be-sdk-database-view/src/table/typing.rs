//! What a grid is told of the formulas in it: what each is, what it names, what it may go on with
//! and what it comes to.

use std::collections::HashSet;
use std::ops::Range;

use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{
    GridArea, GridFormula, GridFormulas, GridNamed, GridReference, GridSuggestion, GridTyping,
};
use be_sdk_formula::{
    Error, Place, Span, SpanKind, Suggestion, SuggestionKind, Typed, Value, closed, letters,
};
use be_sdk_ui_database::{number_text, shown_text};
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::DatabaseField;
use be_type_database::formula::{ColumnWritten, Formula, FormulaColumn, FormulaPiece, FormulaRows};
use uuid::Uuid;

use crate::sheets::held_as;
use crate::table::{Line, TableView};

type Typing = GridTyping<Line, Uuid>;

/// How many places the cells of one reference are outlined in, which a sorted view may scatter.
const MAX_APART: usize = 64;

pub(crate) fn formulas(data: TableView) -> GridFormulas<Line, Uuid> {
    GridFormulas {
        held: Func::new(move |(line, field): (Option<Line>, Uuid)| {
            let formula = data.formula(line, field)?;
            data.formula_text(&formula)
        }),
        read: Func::new(move |typing: Typing| data.read_typing(&typing)),
        named: Func::new(move |(typing, at): (Typing, GridNamed<Uuid>)| data.named(&typing, at)),
    }
}

/// What is typed after the `=`, and where that begins.
fn after_sign(text: &str) -> (&str, usize) {
    match text.strip_prefix('=') {
        Some(formula) => (formula, 1),
        None => (text, 0),
    }
}

impl TableView {
    /// What the cell is worked out from, or with no line the column.
    pub fn formula(&self, line: Option<Line>, field: Uuid) -> Option<Formula> {
        match line {
            Some(Line::Row(row)) => Some(self.working(row, field)?.formula),
            Some(Line::New(_)) => None,
            None => self.with_field(field, |field| field.formula.clone())?,
        }
    }

    /// Whether the column of `field` may be worked out from a formula.
    pub(crate) fn takes_formula(&self, field: Uuid) -> bool {
        let takes = |field: &DatabaseField| field.misread.is_none() && field.inverse.is_none();
        self.with_field(field, takes) == Some(true)
    }

    /// The formula with today's names, as it is typed.
    pub fn formula_text(&self, formula: &Formula) -> Option<String> {
        Some(format!("={}", self.written(formula)?))
    }

    fn written(&self, formula: &Formula) -> Option<String> {
        self.sheets.track();
        self.sheets.with(|book, own| book.show(own, formula).text)
    }

    /// Has the tables that are named in the formula being typed at hand as it is.
    pub(crate) fn seek_as_typed(self) {
        let typing = self.cells.typing();
        create_effect(move || {
            typing.with(|typing| {
                if let Some(typing) = typing.as_ref().filter(|typing| typing.is_formula()) {
                    self.sheets.seek(after_sign(&typing.text).0);
                }
            });
        });
    }

    /// What there is to say of the formula `typing`: what it may go on with only where the caret is
    /// in it. Tracked.
    pub fn read_typing(&self, typing: &Typing) -> GridFormula {
        self.sheets.track();
        let (text, start) = after_sign(&typing.text);
        let moved = |at: Range<usize>| at.start + start..at.end + start;
        let caret = (typing.caret).map(|caret| caret.saturating_sub(start).min(text.len()));
        let suggested = |others: &[String]| {
            let suggested = caret.and_then(|caret| {
                self.sheets
                    .with(|book, own| book.suggested(own, text, caret, others))
            });
            suggested.unwrap_or_default()
        };
        // The tables that go by the word are asked for once there is one.
        let word = text[suggested(&[]).at].to_owned();
        let others = match word.is_empty() || word.contains('.') {
            true => Vec::new(),
            false => {
                let others = self.sheets.tables_named(&word).unwrap_or_default();
                others.into_iter().map(|(_, name)| name).collect()
            }
        };
        let suggested = suggested(&others);
        let names = suggested.names.into_iter();
        let suggestions: Vec<GridSuggestion> = names.map(|name| self.suggestion(name)).collect();

        let read = self
            .sheets
            .with(|book, own| (book.read(own, text), book.read(own, &closed(text)).formula));
        let (typed, whole) = read.unwrap_or_default();
        let Typed {
            formula,
            spans,
            needs,
            ..
        } = typed;
        let value = match text.trim().is_empty() {
            true => Value::Error(Error::Incomplete),
            false => self.tried(typing, &whole),
        };
        let (note, wrong) = match &value {
            // What is not typed to its end names nothing yet, nor does a cell of a row that is made
            // as the formula is kept.
            Value::Error(Error::Name(_))
                if !suggestions.is_empty() || caret.is_some() && !needs.is_empty() =>
            {
                (String::new(), true)
            }
            Value::Error(error) => (hint(error), true),
            Value::Blank => ("= blank".to_owned(), false),
            value => {
                let shown = self.with_field(typing.column, |field| self.shown_value(value, field));
                (format!("= {}", shown.unwrap_or_default()), false)
            }
        };
        GridFormula {
            references: self.references(typing.row, &formula, spans, start),
            word: moved(suggested.at),
            suggestions,
            note,
            wrong,
        }
    }

    fn tried(&self, typing: &Typing, formula: &Formula) -> Value {
        let line = typing.row.or_else(|| {
            let first = |lines: &Vec<Line>| lines.first().copied();
            self.lines.with(first)
        });
        let row = match line {
            Some(Line::Row(row)) => row.as_uuid(),
            _ => Uuid::nil(),
        };
        let column = self.with_field(typing.column, DatabaseField::column);
        let value = column.and_then(|column| {
            self.sheets.with(|book, table| {
                let place = Place { table, column, row };
                book.tried(place, formula)
            })
        });
        value.unwrap_or(Value::Blank)
    }

    /// `value` as a cell of `field` shows it.
    pub(crate) fn shown_value(&self, value: &Value, field: &DatabaseField) -> String {
        match held_as(value.clone(), field) {
            Some(DatabaseValue::Number(number)) => number_text(number, &field.style.number),
            Some(held) => self
                .labels
                .with(|labels| shown_text(&held.into(), field, labels)),
            None => value.text(),
        }
    }

    fn suggestion(&self, suggestion: Suggestion) -> GridSuggestion {
        let Suggestion { name, text, kind } = suggestion;
        let about = match kind {
            SuggestionKind::Column => "column".to_owned(),
            SuggestionKind::Table => "table".to_owned(),
            SuggestionKind::Choice => "choice".to_owned(),
            SuggestionKind::Cell(place) => {
                let value = self.sheets.with(|book, _| book.value(place).text());
                value.unwrap_or_default()
            }
            SuggestionKind::Function(function) => function.arguments().to_owned(),
        };
        GridSuggestion { name, about, text }
    }

    /// What of the formula names cells, each other in a colour of its own, and where those are in
    /// the grid.
    fn references(
        &self,
        line: Option<Line>,
        formula: &Formula,
        spans: Vec<Span>,
        start: usize,
    ) -> Vec<GridReference> {
        let mut colors: Vec<&FormulaPiece> = Vec::new();
        let references = spans.into_iter().filter_map(|Span { at, kind }| {
            let SpanKind::Reference(index) = kind else {
                return None;
            };
            let piece = formula.pieces.get(index)?;
            if matches!(piece, FormulaPiece::Choice(_) | FormulaPiece::Text(_)) {
                return None;
            }
            let known = colors.iter().position(|held| *held == piece);
            let color = known.unwrap_or_else(|| {
                colors.push(piece);
                colors.len() - 1
            });
            Some(GridReference {
                range: at.start + start..at.end + start,
                color,
                areas: match piece.table() {
                    None => self.areas(line, piece),
                    Some(_) => Vec::new(),
                },
            })
        });
        references.collect()
    }

    /// Where the cells are in the grid that `piece` of a formula in `line` names.
    fn areas(&self, line: Option<Line>, piece: &FormulaPiece) -> Vec<GridArea> {
        let column = |field: Uuid| {
            let position =
                |fields: &Vec<DatabaseField>| fields.iter().position(|held| held.id == field);
            self.columns.with(position)
        };
        let whole = || {
            0..self
                .groups
                .with(|groups| groups.iter().map(|group| group.rows.len()).sum())
        };
        let cells = match piece {
            FormulaPiece::Text(_) | FormulaPiece::Choice(_) => None,
            FormulaPiece::Column(named) => column(named.column.id()).map(|at| {
                let rows = match (named.rows, line) {
                    (FormulaRows::This, Some(line)) => self.shown_at(&[line]),
                    _ => vec![whole()],
                };
                (rows, at..at + 1)
            }),
            FormulaPiece::Cell(cell) => column(cell.at.column.id()).map(|at| {
                let row = Line::Row(ObjectId::from_uuid(cell.at.row));
                (self.shown_at(&[row]), at..at + 1)
            }),
            FormulaPiece::Range(range) => {
                let ends = [range.from, range.to];
                let of_fields = ends.map(|end| self.position(end.column.id()));
                let of_rows = ends.map(|end| {
                    let row = ObjectId::from_uuid(end.row);
                    self.places.with(|places| places.get(&row).copied())
                });
                let between = |ends: [Option<usize>; 2]| {
                    let [from, to] = ends;
                    from.zip(to)
                        .map(|(from, to)| from.min(to)..from.max(to) + 1)
                };
                between(of_fields)
                    .zip(between(of_rows))
                    .and_then(|(fields, rows)| {
                        let fields = self.fields.with(|held| {
                            let fields = held[fields].iter();
                            fields.map(|field| field.id).collect::<Vec<Uuid>>()
                        });
                        let mut columns = fields.into_iter().filter_map(column);
                        let first = columns.next()?;
                        let columns = first..columns.last().unwrap_or(first) + 1;
                        let rows = self.rows.keys().with(|held| {
                            let rows = held[rows].iter();
                            rows.copied().map(Line::Row).collect::<Vec<Line>>()
                        });
                        Some((self.shown_at(&rows), columns))
                    })
            }
        };
        let Some((rows, columns)) = cells else {
            return Vec::new();
        };
        let areas = rows.into_iter().map(|rows| GridArea {
            rows,
            columns: columns.clone(),
        });
        areas.collect()
    }

    /// Where the view has these lines, which are in the table's order, those beside each other at
    /// once, and the first [`MAX_APART`] of those that are not.
    fn shown_at(&self, lines: &[Line]) -> Vec<Range<usize>> {
        let Some(first) = lines.first() else {
            return Vec::new();
        };
        let at = self.index(*first);
        self.lines.with(|shown| {
            // As the table has them, unless the view sorts or filters.
            if shown.get(at..at + lines.len()) == Some(lines) {
                return std::iter::once(at..at + lines.len()).collect();
            }
            let asked: HashSet<&Line> = lines.iter().collect();
            let mut found: Vec<Range<usize>> = Vec::new();
            for (at, line) in shown.iter().enumerate() {
                if !asked.contains(line) {
                    continue;
                }
                let places = found.len();
                match found.last_mut().filter(|last| last.end == at) {
                    Some(last) => last.end += 1,
                    None if places == MAX_APART => break,
                    None => found.push(at..at + 1),
                }
            }
            found
        })
    }

    /// What a cell is called in a formula: its column's letter and its row's number, both as the
    /// table has them.
    pub fn cell_name(&self, line: Line, field: Uuid) -> Option<String> {
        let column = letters(self.position(field)?);
        Some(format!("{column}{}", self.index(line) + 1))
    }

    /// What the formula `typing` calls what was pressed: a column, or the cell of the row it is in,
    /// by its name.
    fn named(&self, typing: &Typing, at: GridNamed<Uuid>) -> Option<String> {
        let (before, _) = after_sign(&typing.text);
        let many = || {
            let read = self.sheets.with(|book, own| book.read(own, before));
            read.is_some_and(|read| read.is_many)
        };
        let area = match at {
            GridNamed::Column(field) => return self.column_called(field),
            GridNamed::Cells(area) => area,
        };
        let corner = |row: usize, column: usize| self.cells.cell_of(row, column);
        let (line, field) = corner(area.rows.start, area.columns.start)?;
        if area.is_cell() {
            let is_own = typing.row.is_none_or(|own| own == line);
            return match is_own && !many() {
                true => self.column_called(field),
                false => self.cell_name(line, field),
            };
        }
        let (last, to) = corner(area.rows.end - 1, area.columns.end - 1)?;
        let (from, to) = (self.cell_name(line, field)?, self.cell_name(last, to)?);
        Some(format!("{from}:{to}"))
    }

    fn column_called(&self, field: Uuid) -> Option<String> {
        let column = FormulaColumn {
            table: None,
            column: self.with_field(field, DatabaseField::column)?,
            rows: FormulaRows::This,
            written: ColumnWritten::Name,
        };
        self.written(&Formula {
            pieces: vec![FormulaPiece::Column(column)],
            ..Formula::default()
        })
    }
}

/// What to do about a formula as it is typed.
fn hint(error: &Error) -> String {
    match error {
        Error::Incomplete => "Press a cell or a column to use it".to_owned(),
        Error::Many => "That is a whole column. Wrap it in SUM or AVERAGE.".to_owned(),
        error => error.message(),
    }
}
