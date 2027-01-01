//! What is done to many of a table's cells at once.

use std::collections::{BTreeMap, HashMap};

use be_sdk_beui::be_block_content::{Edit, ObjectId};
use be_sdk_beui::be_sdk::ContentGesture;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{GridArea, GridPick, GridReach};
use be_sdk_beui::{ContentProjection, EditorExt as _};
use be_sdk_ui_database::{DatabaseValueChange, ValueLabels};
use be_type_database::database::{CellValue, Database, DatabaseContent, DatabaseValue, Inverse};
use be_type_database::database_schema::DatabaseField;
use be_type_database::formula::Formula;
use be_type_database::style::{CellStyle, StylePart};
use uuid::Uuid;

use crate::clip::{CopiedCell, CopiedCells};
use crate::table::{Line, TableView};

/// A cell to set.
#[derive(Clone, PartialEq)]
pub(super) struct SetCell {
    pub line: Line,
    pub field: Uuid,
    pub held: Held,
    /// How it looks, where that changes.
    pub style: Option<CellStyle>,
}

/// What a cell is to hold.
#[derive(Clone, PartialEq)]
pub(super) enum Held {
    Value(Option<CellValue>),
    /// The formula typed so, without the `=` before it.
    Typed(String),
    /// A copy of one that many columns and rows away.
    Copied {
        formula: Formula,
        columns: isize,
        rows: isize,
    },
}

/// Where in the table a cell comes from, by its field and its row's place.
#[derive(Clone, Copy)]
struct Origin {
    field: Uuid,
    row: usize,
}

impl SetCell {
    pub fn holding(line: Line, field: Uuid, value: Option<CellValue>) -> Self {
        Self {
            line,
            field,
            held: Held::Value(value),
            style: None,
        }
    }

    pub fn typed(line: Line, field: Uuid, formula: &str) -> Self {
        Self {
            line,
            field,
            held: Held::Typed(formula.to_owned()),
            style: None,
        }
    }
}

impl TableView {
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
        if let Line::Row(row) = line
            && untrack(|| self.working(row, field)).is_some()
        {
            return;
        }
        let ticked = untrack(|| {
            let Line::Row(row) = line else {
                return false;
            };
            let row = self.row(row);
            row.is_some_and(|row| row.value(field) == Some(&DatabaseValue::Boolean(true)))
        });
        let ticked = DatabaseValue::Boolean(!ticked).into();
        self.set_cells(vec![SetCell::holding(line, field, Some(ticked))]);
    }

    pub fn type_cell(&self, line: Line, field: Uuid, text: &str) {
        if let Some(formula) = text.strip_prefix('=') {
            self.type_formula(Some(line), field, formula);
            return;
        }
        let typed = CopiedCell::typed(text.to_owned());
        let cell = untrack(|| {
            let held = self.with_field(field, DatabaseField::clone)?;
            self.labels
                .with(|labels| self.put(&typed, None, line, &held, labels))
        });
        self.set_cells(cell.into_iter().collect());
    }

    /// What has the cell hold what was copied.
    fn put(
        &self,
        cell: &CopiedCell,
        from: Option<Origin>,
        line: Line,
        field: &DatabaseField,
        labels: &ValueLabels,
    ) -> Option<SetCell> {
        let typed = cell.text.as_deref().filter(|_| cell.value.is_none());
        if let Some(formula) = typed.and_then(|text| text.strip_prefix('=')) {
            return Some(SetCell::typed(line, field.id, formula));
        }
        let moved = cell.formula.as_ref().zip(from).and_then(|(formula, from)| {
            let to = (self.position(field.id)?, self.index(line));
            let columns = to.0 as isize - self.position(from.field)? as isize;
            Some(Held::Copied {
                formula: formula.clone(),
                columns,
                rows: to.1 as isize - from.row as isize,
            })
        });
        let (held, style) = match moved {
            Some(held) => (held, cell.style.clone()),
            None => {
                let style = self.style(line, field);
                let (value, style) =
                    cell.put_in(field, &style, from.map(|from| from.field), labels)?;
                (Held::Value(value), style)
            }
        };
        Some(SetCell {
            line,
            field: field.id,
            held,
            style,
        })
    }

    /// What `change` sets of the cell of its field in the line.
    pub(super) fn changed(&self, line: Line, change: DatabaseValueChange) -> SetCell {
        let style = change.format.and_then(|number| {
            let held = |field: &DatabaseField| self.style(line, field);
            let held = untrack(|| self.with_field(change.field_id, held))?;
            Some(CellStyle { number, ..held })
        });
        SetCell {
            line,
            field: change.field_id,
            held: Held::Value(change.value),
            style,
        }
    }

    /// How the cell of `field` in the line looks: on a blank one as a row made there would.
    pub fn style(&self, line: Line, field: &DatabaseField) -> CellStyle {
        let row = match line {
            Line::Row(row) => self.row(row),
            Line::New(_) => None,
        };
        row.map_or_else(|| field.style.clone(), |row| row.style(field))
    }

    /// The cells of `area`, for the clipboard.
    pub fn copied(&self, area: GridArea) -> CopiedCells {
        untrack(|| {
            let fields = self.columns.with(|columns| columns[area.columns].to_vec());
            let lines = self.lines.with(|lines| lines[area.rows].to_vec());
            let rows = self.labels.with(|labels| {
                let rows = lines.iter().map(|line| {
                    let cell = |field| self.copied_cell(*line, field, labels);
                    fields.iter().map(cell).collect::<Vec<CopiedCell>>()
                });
                rows.collect::<Vec<Vec<CopiedCell>>>()
            });
            CopiedCells {
                table: self.database_id.get(),
                fields: fields.iter().map(|field| field.id).collect(),
                lines: lines.iter().map(|line| self.index(*line) as u64).collect(),
                rows,
            }
        })
    }

    fn copied_cell(&self, line: Line, field: &DatabaseField, labels: &ValueLabels) -> CopiedCell {
        let (row, working) = match line {
            Line::Row(row) => (self.row(row), self.working(row, field.id)),
            Line::New(_) => (None, None),
        };
        CopiedCell {
            formula: working.map(|working| working.formula),
            ..CopiedCell::of(row.as_deref(), field, labels)
        }
    }

    pub fn clear(&self, area: &GridArea) {
        let cells = area.rows.clone().flat_map(|row| {
            let place = move |column| untrack(|| self.cells.cell_of(row, column));
            area.columns.clone().filter_map(place)
        });
        let cells = cells.map(|(line, field)| SetCell::holding(line, field, None));
        self.set_cells(cells.collect());
    }

    /// Puts the cells where `area` starts, making the rows they need, and selects them. One cell, or
    /// cells that go into `area` a whole number of times, fill it.
    pub fn paste(&self, area: &GridArea, copied: &CopiedCells) {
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
        let lines = area.rows.start..area.rows.start + repeated(area.rows.len(), high);
        let end = area.columns.start + repeated(area.columns.len(), wide);
        let columns = area.columns.start..end.min(count);
        let cells = untrack(|| {
            let fields = self.columns.with(|held| held[columns.clone()].to_vec());
            let is_own = copied.table.is_some() && copied.table == self.database_id.get();
            self.labels.with(|labels| {
                let lines = lines.clone().enumerate().map(|(down, line)| {
                    let (line, row) = (self.line_at(line), &copied.rows[down % high]);
                    let from = copied.lines.get(down % high).filter(|_| is_own);
                    let cells = fields
                        .iter()
                        .enumerate()
                        .filter_map(move |(across, field)| {
                            let cell = row.get(across % wide)?;
                            let from = from.and_then(|row| {
                                Some(Origin {
                                    field: *copied.fields.get(across % wide)?,
                                    row: *row as usize,
                                })
                            });
                            self.put(cell, from, line, field, labels)
                        });
                    cells.collect::<Vec<SetCell>>()
                });
                lines.flatten().collect::<Vec<SetCell>>()
            })
        });
        self.set_cells(cells);
        self.cells.select_area(&GridArea {
            rows: lines,
            columns,
        });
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

    /// Goes on from the cells of `from` over the rest of `to`, which is longer one way: numbers, dates
    /// and numbered text as evenly apart as they are there, anything else over again.
    pub fn fill(&self, from: &GridArea, to: &GridArea) {
        let down = to.columns == from.columns;
        let cells = untrack(|| {
            let fields = self.columns.with(|columns| columns.clone());
            let held = |line: usize, column: usize, labels: &ValueLabels| {
                self.copied_cell(self.line_at(line), &fields[column], labels)
            };
            let (runs, along, wanted) = match down {
                true => (to.columns.clone(), from.rows.clone(), to.rows.clone()),
                false => (to.rows.clone(), from.columns.clone(), to.columns.clone()),
            };
            self.labels.with(|labels| {
                let mut cells = Vec::new();
                for run in runs {
                    let at = |along: usize| match down {
                        true => (along, run),
                        false => (run, along),
                    };
                    let held: Vec<CopiedCell> = along
                        .clone()
                        .map(|place| {
                            let (line, column) = at(place);
                            held(line, column, labels)
                        })
                        .collect();
                    let styles: Vec<Option<CellStyle>> =
                        held.iter().map(|cell| cell.style.clone()).collect();
                    let series = Series::of(held);
                    for place in wanted.clone().filter(|place| !along.contains(place)) {
                        let (line, column) = at(place);
                        let field = &fields[column];
                        // A run down is of one field. One across goes on from several, each by its place.
                        let steps = place as i64 - along.start as i64;
                        let of = steps.rem_euclid(along.len() as i64) as usize;
                        let (from, source) = at(along.start + of);
                        let source = &fields[source];
                        let filled = match series.at(steps) {
                            Filled::Again(cell) => cell.clone(),
                            Filled::On(value) => {
                                let style = styles[of].clone().unwrap_or_default();
                                CopiedCell::holding(value.into(), style, source, labels)
                            }
                        };
                        let from = Origin {
                            field: source.id,
                            row: self.index(self.line_at(from)),
                        };
                        cells.extend(self.put(
                            &filled,
                            Some(from),
                            self.line_at(line),
                            field,
                            labels,
                        ));
                    }
                }
                cells
            })
        });
        self.set_cells(cells);
    }

    /// Has every cell selected look as `part` says, in a step to undo. Of columns selected whole the
    /// fields say it, and so of the rows made later.
    pub fn restyle(&self, part: &StylePart) {
        let (Some(table), Some(area)) = (
            self.database_id.get_untracked(),
            self.cells.area.get_untracked(),
        ) else {
            return;
        };
        if self.table_read_only.get_untracked() {
            return;
        }
        let fields = self
            .columns
            .with_untracked(|columns| columns[area.columns].to_vec());
        let whole = untrack(|| self.cells.holds_whole_columns());
        let (whole, cells): (Vec<DatabaseField>, Vec<DatabaseField>) = fields
            .into_iter()
            .filter(|field| !field.is_newer())
            .partition(|field| whole && field.inverse.is_none());
        let rows = self.lines.with_untracked(|lines| {
            let lines = lines[area.rows].iter();
            let rows = lines.filter_map(|line| match line {
                Line::Row(row) => Some(*row),
                Line::New(_) => None,
            });
            rows.collect::<Vec<ObjectId>>()
        });
        let cells = rows.iter().flat_map(|row| {
            let cells = cells.iter();
            let cells = cells.filter(|field| self.takes(Line::Row(*row), field.id));
            cells.map(|field| (*row, field.id, [part.clone()]))
        });
        let mut edit = self.style_edit(cells);
        let content = self.editor.content_signal::<DatabaseContent>(table);
        for field in whole {
            let whole = content.read(|content| Database::style_field(content, field.id, part));
            edit.0.extend(whole.unwrap_or_default().0);
        }
        if !edit.0.is_empty() {
            let step = content.begin_gesture();
            content.operate_in(step, edit);
            content.commit_gesture(step);
        }
    }

    /// The edit that has these cells look as their parts say.
    pub(super) fn style_edit(
        &self,
        cells: impl IntoIterator<Item = (ObjectId, Uuid, impl IntoIterator<Item = StylePart>)>,
    ) -> Edit {
        let cells = cells.into_iter().filter_map(|(row, field, parts)| {
            let held = self.rows.try_get(&row)?.get_untracked();
            let edit = |field: &DatabaseField| held.set_style(row, field, parts);
            untrack(|| self.with_field(field, edit))
        });
        cells.flat_map(|edit| edit.0).collect()
    }

    /// Sets the cells, in a step to undo of its own in each table it changes.
    fn set_cells(&self, cells: Vec<SetCell>) {
        self.change_cells(cells, true);
    }

    /// Sets the cells. Those that take no change are left as they are, and the selection follows the
    /// lines it is on.
    pub(super) fn change_cells(&self, cells: Vec<SetCell>, alone: bool) {
        let Some(table) = self.database_id.get_untracked() else {
            return;
        };
        if self.waits(&cells) {
            return;
        }
        let rows = self.rows.keys().with_untracked(Clone::clone);
        let selected = self.cells.picked.get_untracked();
        let reach = self.cells.reach.get_untracked();
        let named = cells.iter().map(|cell| cell.line);
        let named = named.chain(selected.map(|selected| selected.row));
        let named = named.chain(reach.and_then(|reach| reach.row));
        let mut named: Vec<ObjectId> = named
            .filter_map(|line| match line {
                Line::Row(row) => Some(row),
                Line::New(_) => None,
            })
            .collect();
        named.sort_unstable();
        named.dedup();
        let places: HashMap<ObjectId, usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| named.binary_search(row).is_ok())
            .map(|(place, row)| (*row, place))
            .collect();
        let place = |line: Line| match line {
            Line::Row(row) => places.get(&row).copied(),
            Line::New(at) => Some(rows.len() + at),
        };
        let inverses = self.inverses.get_untracked();
        let inverse = |field: Uuid| inverses.iter().find(|inverse| inverse.id == field);
        let mut own = Vec::new();
        let mut formulas = Vec::new();
        let mut styles = Vec::new();
        let mut links: BTreeMap<Uuid, Vec<(usize, &Inverse, Option<CellValue>)>> = BTreeMap::new();
        for set in cells {
            let SetCell {
                line,
                field,
                held,
                style,
            } = set;
            let Some(place) = place(line).filter(|_| self.takes(line, field)) else {
                continue;
            };
            styles.extend(style.map(|style| (place, field, style)));
            let cell = match held {
                Held::Value(cell) => cell,
                held if inverse(field).is_none() => {
                    formulas.push((place, field, held));
                    continue;
                }
                _ => continue,
            };
            match inverse(field) {
                Some(inverse) => {
                    let linked =
                        matches!(&cell, Some(CellValue::Links(links)) if !links.is_empty());
                    if linked && place >= rows.len() {
                        // The row they link to, which has nothing of its own.
                        own.push((place, field, Some(CellValue::Links(Vec::new()))));
                    }
                    links
                        .entry(inverse.source)
                        .or_default()
                        .push((place, inverse, cell));
                }
                None => own.push((place, field, cell)),
            }
        }
        let held = selected.map(|selected| (selected.row, place(selected.row)));
        let held_far = reach.map(|reach| reach.row.map(|line| (line, place(line))));

        let content = self.editor.content_signal::<DatabaseContent>(table);
        // What a cell holds and how it looks are two edits, and one to undo.
        let alone = alone || !styles.is_empty() || !formulas.is_empty();
        let step = alone.then(|| content.begin_gesture());
        let others_refer = !formulas.is_empty() || self.named_by_others.get_untracked();
        own.extend(self.settle(formulas, &content, step));
        let edit =
            content.read(|content| Database::set_cells(content, self.made(), own, others_refer));
        if let Ok(edit) = edit
            && !edit.0.is_empty()
        {
            operate(&content, step, edit);
        }
        let now = self.rows.keys().with_untracked(Clone::clone);
        let styles = styles
            .into_iter()
            .filter_map(|(place, field, style)| Some((*now.get(place)?, field, style.parts())));
        let edit = self.style_edit(styles);
        if !edit.0.is_empty() {
            operate(&content, step, edit);
        }
        for (source, links) in links {
            let content = self.editor.content_signal::<DatabaseContent>(source);
            let step = match source == table {
                true => step,
                false => alone.then(|| content.begin_gesture()),
            };
            for (place, inverse, cell) in links {
                let Some(row) = now.get(place) else {
                    continue;
                };
                if let Some(edit) = self.inverse_edit(inverse, *row, cell) {
                    operate(&content, step, edit);
                }
            }
            if let Some(step) = step.filter(|_| source != table) {
                content.commit_gesture(step);
            }
        }
        if let Some(step) = step {
            content.commit_gesture(step);
        }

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
            if line != selected.row {
                self.cells.picked.set(Some(GridPick {
                    row: line,
                    ..selected
                }));
                let gone = match selected.row {
                    Line::Row(row) => Some((row, line)),
                    Line::New(_) => None,
                };
                self.cleared.set(gone);
            }
        }
        if let Some((reach, held)) = reach.zip(held_far) {
            let line = held.map(follow);
            if line != reach.row {
                self.cells.reach.set(Some(GridReach { row: line, ..reach }));
            }
        }
    }
}

pub(super) fn operate(
    content: &ContentProjection<DatabaseContent>,
    step: Option<ContentGesture>,
    edit: Edit,
) {
    match step {
        Some(step) => content.operate_in(step, edit),
        None => content.operate(edit),
    }
}

/// How many of the lines are rows: the blank ones come after them all.
pub(super) fn rows_in(lines: &[Line]) -> usize {
    lines.partition_point(|line| matches!(line, Line::Row(_)))
}

/// What a fill goes on with.
enum Series {
    Numbers {
        first: f64,
        step: f64,
        /// How many digits come after the point of any of them, which is where adding steps of a
        /// fraction goes wrong (0.1 + 0.2).
        decimals: usize,
    },
    Dates {
        first: i64,
        step: i64,
    },
    Moments {
        first: i64,
        step: i64,
    },
    /// The same words with a number after them, as in "Week 1".
    Counted {
        words: String,
        /// How many digits the number has at least, where it began with a zero.
        digits: usize,
        first: i64,
        step: i64,
    },
    Repeated(Vec<CopiedCell>),
}

/// What one cell of a fill has.
enum Filled<'a> {
    Again(&'a CopiedCell),
    On(DatabaseValue),
}

impl Series {
    fn of(held: Vec<CopiedCell>) -> Self {
        let value = |cell: &CopiedCell| match &cell.value {
            Some(CellValue::Value(value)) if cell.formula.is_none() => Some(value.clone()),
            _ => None,
        };
        let values: Option<Vec<DatabaseValue>> = held.iter().map(value).collect();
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
        // One alone goes on by one.
        let even = |values: Vec<i64>| {
            let step = values.get(1).map_or(1, |second| second - values[0]);
            values
                .windows(2)
                .all(|pair| pair[1] - pair[0] == step)
                .then_some((values[0], step))
        };
        let values = values.as_deref().unwrap_or_default();
        let all = |read: &dyn Fn(&DatabaseValue) -> Option<i64>| {
            let values: Option<Vec<i64>> = values.iter().map(read).collect();
            values.filter(|values| !values.is_empty()).and_then(even)
        };
        let numbers: Option<Vec<f64>> = values.iter().map(number).collect();
        if let Some(numbers) = numbers.filter(|numbers| numbers.len() > 1) {
            let step = numbers[1] - numbers[0];
            let near = |pair: &[f64]| (pair[1] - pair[0] - step).abs() <= step.abs() * 1e-9;
            if numbers.windows(2).all(near) {
                return Self::Numbers {
                    first: numbers[0],
                    step,
                    decimals: numbers.iter().map(decimals).max().unwrap_or(0),
                };
            }
        }
        if let Some((first, step)) = all(&date) {
            return Self::Dates { first, step };
        }
        // A time alone is the same time again.
        if values.len() > 1
            && let Some((first, step)) = all(&moment)
        {
            return Self::Moments { first, step };
        }
        let counted = |value: &DatabaseValue| match value {
            DatabaseValue::String(text) => {
                let words = text.trim_end_matches(|last: char| last.is_ascii_digit());
                let number = &text[words.len()..];
                let digits = if number.starts_with('0') {
                    number.len()
                } else {
                    0
                };
                let number = number.parse::<i32>().ok()?;
                (!words.is_empty()).then(|| (words.to_owned(), digits, number.into()))
            }
            _ => None,
        };
        let first = values.first().and_then(counted);
        if let Some((words, digits, _)) = first
            && let Some((first, step)) = all(&|value| {
                let (before, _, number) = counted(value)?;
                (before == words).then_some(number)
            })
        {
            return Self::Counted {
                words,
                digits,
                first,
                step,
            };
        }
        Self::Repeated(held)
    }

    /// What is `place` cells on from the first, which is before it where that is negative.
    fn at(&self, place: i64) -> Filled<'_> {
        Filled::On(match self {
            Self::Numbers {
                first,
                step,
                decimals,
            } => {
                let number = first + step * place as f64;
                let number = format!("{number:.decimals$}").parse().unwrap_or(number);
                DatabaseValue::Number(number)
            }
            Self::Dates { first, step } => DatabaseValue::Date(first + step * place),
            Self::Moments { first, step } => DatabaseValue::LocalDateTime(first + step * place),
            Self::Counted {
                words,
                digits,
                first,
                step,
            } => {
                let number = (first + step * place).abs();
                DatabaseValue::String(format!("{words}{number:0digits$}"))
            }
            Self::Repeated(held) => {
                return Filled::Again(&held[place.rem_euclid(held.len() as i64) as usize]);
            }
        })
    }
}

fn decimals(number: &f64) -> usize {
    let text = number.to_string();
    text.split_once('.')
        .map_or(0, |(_, fraction)| fraction.len())
}
