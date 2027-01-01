//! What is selected among a table's cells, and what is done to all of it at once.

use std::collections::{BTreeMap, HashMap};

use be_sdk_beui::EditorExt as _;
use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_ui_database::{cell_text, shown_text, typed_cell};
use be_type_database::database::{CellValue, Database, DatabaseContent, DatabaseValue, Inverse};
use be_type_database::database_schema::DatabaseField;
use uuid::Uuid;

use crate::area::{Area, Reach, Selection};
use crate::clip::{CopiedCell, CopiedCells};
use crate::table::{Line, TableView};

/// Cells to set, by their places.
type Cells = Vec<(Line, Uuid, Option<CellValue>)>;

impl TableView {
    /// What is selected, by its places: the cell alone, or as far as the selection reaches.
    pub(super) fn watch_area(
        lines: Memo<Vec<Line>>,
        columns: Memo<Vec<DatabaseField>>,
        selected: Signal<Option<Selection>>,
        reach: Signal<Option<Reach>>,
    ) -> Memo<Option<Area>> {
        create_memo(move || {
            let selected = selected.get()?;
            let field = selected.field?;
            let reach = reach.get();
            let (line, far) = lines.with(|lines| {
                let place = |line: Line| lines.iter().position(|held| *held == line);
                let line = place(selected.line)?;
                let far = reach.map(|reach| match reach.line {
                    Some(far) => place(far).map(|far| (far, far)),
                    None => Some((0, rows_in(lines).saturating_sub(1))),
                });
                Some((line, far.flatten()))
            })?;
            let (column, across) = columns.with(|columns| {
                let place = |field: Uuid| columns.iter().position(|held| held.id == field);
                let column = place(field)?;
                let across = reach.map(|reach| match reach.field {
                    Some(far) => place(far).map(|far| (far, far)),
                    None => Some((0, columns.len().saturating_sub(1))),
                });
                Some((column, across.flatten()))
            })?;
            let cell = Area::cell(line, column);
            Some(match (far, across) {
                (Some((top, bottom)), Some((left, right))) => {
                    cell.with(top, left).with(bottom, right)
                }
                _ => cell,
            })
        })
    }

    /// Where the selected cell is.
    pub fn cursor(&self) -> Option<(usize, usize)> {
        let selected = self.selected.get()?;
        let line = self
            .lines
            .with(|lines| lines.iter().position(|line| *line == selected.line))?;
        Some((line, self.column_at(selected.field?)?))
    }

    /// Where the corner across from the selected cell is: the cell itself, of one alone.
    pub fn corner(&self) -> Option<(usize, usize)> {
        let (line, column) = self.cursor()?;
        let area = self.area.get()?;
        let far = |held: std::ops::Range<usize>, at: usize| match at == held.start {
            true => held.end - 1,
            false => held.start,
        };
        Some((far(area.lines, line), far(area.columns, column)))
    }

    pub(crate) fn column_at(&self, field: Uuid) -> Option<usize> {
        self.columns
            .with(|columns| columns.iter().position(|held| held.id == field))
    }

    pub fn cell_of(&self, line: usize, column: usize) -> Option<(Line, Uuid)> {
        let line = self.lines.with(|lines| lines.get(line).copied())?;
        let field = self
            .columns
            .with(|columns| columns.get(column).map(|field| field.id))?;
        Some((line, field))
    }

    pub fn select_at(&self, line: usize, column: usize) {
        if let Some((line, field)) = untrack(|| self.cell_of(line, column)) {
            self.select(line, Some(field));
        }
    }

    /// Has the selection go from the selected cell to this one.
    pub fn reach_to(&self, line: usize, column: usize) {
        if let Some((line, field)) = untrack(|| self.cell_of(line, column)) {
            self.reach.set(Some(Reach {
                line: Some(line),
                field: Some(field),
            }));
        }
    }

    /// Selects `area`, whose first cell is the selected one.
    pub fn select_area(&self, area: &Area) {
        self.select_at(area.lines.start, area.columns.start);
        if !area.is_cell() {
            self.reach_to(area.lines.end - 1, area.columns.end - 1);
        }
    }

    /// Selects every cell of the line, and of those to the selected one with `extend`.
    pub fn select_line(&self, line: usize, extend: bool) {
        if !extend || self.selected.with_untracked(Option::is_none) {
            self.select_at(line, 0);
        }
        let line = self.lines.with_untracked(|lines| lines.get(line).copied());
        self.reach.set(Some(Reach { line, field: None }));
    }

    /// Selects every row's cell of the column, and of those to the selected one with `extend`.
    pub fn select_column(&self, field: Uuid, extend: bool) {
        if !extend || self.selected.with_untracked(Option::is_none) {
            let first = self.lines.with_untracked(|lines| lines.first().copied());
            let Some(first) = first else {
                return;
            };
            self.select(first, Some(field));
        }
        self.reach.set(Some(Reach {
            line: None,
            field: Some(field),
        }));
    }

    pub fn select_all(&self) {
        self.select_at(0, 0);
        self.reach.set(Some(Reach {
            line: None,
            field: None,
        }));
    }

    /// The cell's value as the view has it, and whether one is there.
    fn cell_at(&self, line: Line, field: &DatabaseField) -> Option<CellValue> {
        match line {
            Line::Row(row) => self.row(row)?.cell(field),
            Line::New(_) => None,
        }
    }

    pub fn is_filled(&self, line: usize, column: usize) -> bool {
        untrack(|| {
            let line = self.lines.with(|lines| lines.get(line).copied());
            let field = self.columns.with(|columns| columns.get(column).cloned());
            line.zip(field)
                .is_some_and(|(line, field)| self.cell_at(line, &field).is_some())
        })
    }

    /// The text of a cell, as it is typed.
    pub fn text_at(&self, line: Line, field: Uuid) -> String {
        untrack(|| {
            let Line::Row(row) = line else {
                return String::new();
            };
            let field = self.with_field(field, DatabaseField::clone);
            let (Some(row), Some(field)) = (self.row(row), field) else {
                return String::new();
            };
            self.labels.with(|labels| cell_text(&row, &field, labels))
        })
    }

    /// Whether a cell takes what is typed in it.
    pub fn takes(&self, line: Line, field: Uuid) -> bool {
        untrack(|| {
            let locked = match line {
                Line::Row(row) => self.is_locked(row, field),
                Line::New(_) => self
                    .with_field(field, DatabaseField::is_newer)
                    .unwrap_or(true),
            };
            !locked && !self.table_read_only.get()
        })
    }

    /// Ticks the box a cell holds, or takes the tick off.
    pub fn toggle(&self, line: Line, field: Uuid) {
        let ticked = untrack(|| {
            let Line::Row(row) = line else {
                return false;
            };
            let row = self.row(row);
            row.is_some_and(|row| row.value(field) == Some(&DatabaseValue::Boolean(true)))
        });
        self.set_cell(line, field, Some(DatabaseValue::Boolean(!ticked).into()));
    }

    /// How many rows the view shows.
    pub fn row_count(&self) -> usize {
        self.lines.with_untracked(|lines| rows_in(lines))
    }

    pub fn type_cell(&self, line: Line, field: Uuid, text: &str) {
        let cell = untrack(|| {
            let field = self.with_field(field, DatabaseField::clone)?;
            self.labels.with(|labels| typed_cell(text, &field, labels))
        });
        self.set_cell(line, field, cell);
    }

    fn selected_area(&self) -> Option<Area> {
        self.area.get_untracked()
    }

    /// The selected cells, for the clipboard.
    pub fn copied(&self) -> Option<CopiedCells> {
        let area = self.selected_area()?;
        untrack(|| {
            let fields = self.columns.with(|columns| columns[area.columns].to_vec());
            let lines = self.lines.with(|lines| lines[area.lines].to_vec());
            let rows = self.labels.with(|labels| {
                let rows = lines.iter().map(|line| {
                    let row = match line {
                        Line::Row(row) => self.row(*row),
                        Line::New(_) => None,
                    };
                    let cell = |field: &DatabaseField| {
                        row.as_ref()
                            .map_or_else(CopiedCell::default, |row| CopiedCell {
                                value: row.cell(field),
                                text: cell_text(row, field, labels),
                            })
                    };
                    fields.iter().map(cell).collect::<Vec<CopiedCell>>()
                });
                rows.collect::<Vec<Vec<CopiedCell>>>()
            });
            Some(CopiedCells { rows })
        })
    }

    pub fn clear(&self) {
        let Some(area) = self.selected_area() else {
            return;
        };
        if area.is_cell() {
            if let Some((line, field)) =
                untrack(|| self.cell_of(area.lines.start, area.columns.start))
            {
                self.set_cell(line, field, None);
            }
            return;
        }
        let cells = area.lines.flat_map(|line| {
            let place = move |column| untrack(|| self.cell_of(line, column));
            area.columns.clone().filter_map(place)
        });
        self.set_cells(cells.map(|(line, field)| (line, field, None)).collect());
    }

    /// Puts the cells where the selection starts, making the rows they need, and selects them. One
    /// cell, or cells that go into the selection a whole number of times, fill it.
    pub fn paste(&self, copied: &CopiedCells) {
        let Some(area) = self.selected_area() else {
            return;
        };
        let high = copied.rows.len();
        let wide = copied.rows.iter().map(Vec::len).max().unwrap_or(0);
        if high == 0 || wide == 0 {
            return;
        }
        let repeated = |held: usize, count: usize| match held.is_multiple_of(count) {
            true => held,
            false => count,
        };
        let count = self.columns.with_untracked(Vec::len);
        let lines = area.lines.start..area.lines.start + repeated(area.lines.len(), high);
        let end = area.columns.start + repeated(area.columns.len(), wide);
        let columns = area.columns.start..end.min(count);
        let cells = untrack(|| {
            let fields = self.columns.with(|held| held[columns.clone()].to_vec());
            self.labels.with(|labels| {
                let lines = lines.clone().enumerate().map(|(down, line)| {
                    let (line, row) = (self.line_at(line), &copied.rows[down % high]);
                    let cells = fields
                        .iter()
                        .enumerate()
                        .filter_map(move |(across, field)| {
                            let cell = row.get(across % wide)?;
                            let value = cell.value.clone();
                            let value = value.filter(|value| goes_in(value, field));
                            let value = value.or_else(|| typed_cell(&cell.text, field, labels));
                            Some((line, field.id, value))
                        });
                    cells.collect::<Cells>()
                });
                lines.flatten().collect::<Cells>()
            })
        });
        self.set_cells(cells);
        self.select_area(&Area { lines, columns });
    }

    /// The line at this place of the view, and past its last the blank ones that go on from there.
    fn line_at(&self, line: usize) -> Line {
        self.lines.with(|lines| {
            let rows = rows_in(lines);
            match line < rows {
                true => lines[line],
                false => Line::New(line - rows),
            }
        })
    }

    /// Goes on from the cells of `from` over the rest of `to`, which is longer one way: numbers and
    /// dates as evenly apart as they are there, anything else over again.
    pub fn fill(&self, from: &Area, to: &Area) {
        let down = to.columns == from.columns;
        let cells = untrack(|| {
            let fields = self.columns.with(|columns| columns.clone());
            let value =
                |line: usize, column: usize| self.cell_at(self.line_at(line), &fields[column]);
            let (runs, along, wanted) = match down {
                true => (to.columns.clone(), from.lines.clone(), to.lines.clone()),
                false => (to.lines.clone(), from.columns.clone(), to.columns.clone()),
            };
            let mut cells = Cells::new();
            for run in runs {
                let at = |along: usize| match down {
                    true => (along, run),
                    false => (run, along),
                };
                let held: Vec<Option<CellValue>> = along
                    .clone()
                    .map(|place| {
                        let (line, column) = at(place);
                        value(line, column)
                    })
                    .collect();
                let series = Series::of(held);
                for place in wanted.clone().filter(|place| !along.contains(place)) {
                    let (line, column) = at(place);
                    let field = &fields[column];
                    let filled = series.at(place as i64 - along.start as i64);
                    let filled = filled.map(|filled| match goes_in(&filled, field) {
                        true => Some(filled),
                        false => {
                            let (_, source) = at(along.start);
                            self.labels.with(|labels| {
                                let text = shown_text(&filled, &fields[source], labels);
                                typed_cell(&text, field, labels)
                            })
                        }
                    });
                    cells.push((self.line_at(line), field.id, filled.flatten()));
                }
            }
            cells
        });
        self.set_cells(cells);
        self.select_area(to);
    }

    /// Has every cell selected hold what the first does of its column (`down`) or its row; of one
    /// line alone, what the line before it does.
    pub fn fill_from_first(&self, down: bool) {
        let Some(mut area) = self.selected_area() else {
            return;
        };
        let along = match down {
            true => &mut area.lines,
            false => &mut area.columns,
        };
        if along.len() == 1 {
            let Some(before) = along.start.checked_sub(1) else {
                return;
            };
            along.start = before;
        }
        let first = along.start..along.start + 1;
        let from = match down {
            true => Area {
                lines: first,
                columns: area.columns.clone(),
            },
            false => Area {
                lines: area.lines.clone(),
                columns: first,
            },
        };
        self.fill(&from, &area);
    }

    /// Sets the cells, in one step to undo. Those that take no change are left as they are, and the
    /// selection follows the lines it is on.
    pub fn set_cells(&self, cells: Cells) {
        let Some(table) = self.database_id.get_untracked() else {
            return;
        };
        let rows = self.rows.keys().with_untracked(Clone::clone);
        let places: HashMap<ObjectId, usize> = rows
            .iter()
            .enumerate()
            .map(|(place, row)| (*row, place))
            .collect();
        let place = |line: Line| match line {
            Line::Row(row) => places.get(&row).copied(),
            Line::New(at) => Some(rows.len() + at),
        };
        let inverses = self.inverses.get_untracked();
        let inverse = |field: Uuid| inverses.iter().find(|inverse| inverse.id == field);
        let mut own = Vec::new();
        let mut links: BTreeMap<Uuid, Vec<(usize, &Inverse, Option<CellValue>)>> = BTreeMap::new();
        for (line, field, cell) in cells {
            let Some(place) = place(line).filter(|_| self.takes(line, field)) else {
                continue;
            };
            match inverse(field) {
                Some(inverse) => links
                    .entry(inverse.source)
                    .or_default()
                    .push((place, inverse, cell)),
                None => own.push((place, field, cell)),
            }
        }
        let selected = self.selected.get_untracked();
        let reach = self.reach.get_untracked();
        let held = selected.map(|selected| (selected.line, place(selected.line)));
        let held_far = reach.map(|reach| reach.line.map(|line| (line, place(line))));

        let content = self.editor.content_signal::<DatabaseContent>(table);
        let step = content.begin_gesture();
        let edit = content.read(|content| Database::set_cells(content, self.made(), own));
        if let Ok(edit) = edit
            && !edit.0.is_empty()
        {
            content.operate_in(step, edit);
        }
        let now = self.rows.keys().with_untracked(Clone::clone);
        for (source, links) in links {
            for (place, inverse, cell) in links {
                let Some(row) = now.get(place) else {
                    continue;
                };
                let Some(edit) = self.inverse_edit(inverse, *row, cell) else {
                    continue;
                };
                match source == table {
                    true => content.operate_in(step, edit),
                    false => self
                        .editor
                        .content_signal::<DatabaseContent>(source)
                        .operate(edit),
                }
            }
        }
        content.commit_gesture(step);

        let follow = |(line, place): (Line, Option<usize>)| match place {
            Some(place) => match now.get(place) {
                // A row that is there still, wherever it is.
                _ if matches!(line, Line::Row(row) if now.contains(&row)) => line,
                Some(row) => Line::Row(*row),
                None => Line::New(place - now.len()),
            },
            None => line,
        };
        if let Some((selected, held)) = selected.zip(held) {
            let line = follow(held);
            if line != selected.line {
                self.selected.set(Some(Selection { line, ..selected }));
                let gone = match selected.line {
                    Line::Row(row) => Some((row, line)),
                    Line::New(_) => None,
                };
                self.cleared.set(gone);
            }
        }
        if let Some((reach, held)) = reach.zip(held_far) {
            let line = held.map(follow);
            if line != reach.line {
                self.reach.set(Some(Reach { line, ..reach }));
            }
        }
    }
}

/// How many of the lines are rows: the blank ones come after them all.
fn rows_in(lines: &[Line]) -> usize {
    lines.partition_point(|line| matches!(line, Line::Row(_)))
}

/// Whether the value is one the field may hold as it is, rather than by its text.
fn goes_in(value: &CellValue, field: &DatabaseField) -> bool {
    match value {
        CellValue::Value(value) => field.suits(value),
        CellValue::Links(links) => {
            let to = field.relation_options.database;
            links.iter().all(|link| Some(link.database) == to)
                && (field.relation_options.multiple || links.len() == 1)
        }
    }
}

/// What a fill goes on with.
enum Series {
    Numbers { first: f64, step: f64 },
    Dates { first: i64, step: i64 },
    Moments { first: i64, step: i64 },
    Repeated(Vec<Option<CellValue>>),
}

impl Series {
    fn of(held: Vec<Option<CellValue>>) -> Self {
        let value = |cell: &Option<CellValue>| match cell {
            Some(CellValue::Value(value)) => Some(value.clone()),
            _ => None,
        };
        let values: Option<Vec<DatabaseValue>> = held.iter().map(value).collect();
        let values = values.filter(|values| values.len() > 1);
        let number = |value: &DatabaseValue| match value {
            DatabaseValue::Number(number) => Some(*number),
            _ => None,
        };
        let date = |value: &DatabaseValue| match value {
            DatabaseValue::Date(days) => Some(*days),
            _ => None,
        };
        let moment = |value: &DatabaseValue| match value {
            DatabaseValue::LocalDateTime(minutes) => Some(*minutes),
            _ => None,
        };
        let even = |values: Vec<i64>| {
            let step = values[1] - values[0];
            values
                .windows(2)
                .all(|pair| pair[1] - pair[0] == step)
                .then_some((values[0], step))
        };
        let values = values.as_deref().unwrap_or_default();
        let all = |read: &dyn Fn(&DatabaseValue) -> Option<i64>| {
            let values: Option<Vec<i64>> = values.iter().map(read).collect();
            values.filter(|values| values.len() > 1).and_then(even)
        };
        let numbers: Option<Vec<f64>> = values.iter().map(number).collect();
        if let Some(numbers) = numbers.filter(|numbers| numbers.len() > 1) {
            let step = numbers[1] - numbers[0];
            let near = |pair: &[f64]| (pair[1] - pair[0] - step).abs() <= step.abs() * 1e-9;
            if numbers.windows(2).all(near) {
                return Self::Numbers {
                    first: numbers[0],
                    step,
                };
            }
        }
        if let Some((first, step)) = all(&date) {
            return Self::Dates { first, step };
        }
        if let Some((first, step)) = all(&moment) {
            return Self::Moments { first, step };
        }
        Self::Repeated(held)
    }

    /// What is `place` cells on from the first, which is before it where that is negative.
    fn at(&self, place: i64) -> Option<CellValue> {
        let value = match self {
            Self::Numbers { first, step } => {
                DatabaseValue::Number(tidy(first + step * place as f64))
            }
            Self::Dates { first, step } => DatabaseValue::Date(first + step * place),
            Self::Moments { first, step } => DatabaseValue::LocalDateTime(first + step * place),
            Self::Repeated(held) => {
                return held[place.rem_euclid(held.len() as i64) as usize].clone();
            }
        };
        Some(value.into())
    }
}

/// The number without what adding steps of a fraction leaves at its end (0.1 + 0.2).
fn tidy(number: f64) -> f64 {
    format!("{number:.12e}").parse().unwrap_or(number)
}
