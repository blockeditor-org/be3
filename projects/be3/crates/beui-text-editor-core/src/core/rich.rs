use std::ops::Range;
use std::sync::Arc;

use super::{
    Core, CursorPosition, MarkValue, Position, TextMark, UDDirection, UndoClassification,
    resolve_selection,
};
use crate::LineRange;
use crate::document::{DocumentEdit, DocumentRead, DocumentView};
use crate::rich::{
    Change, Expand, Formats, MarkSet, Name, Scope, VOID, Value, line_end, line_start,
};
use crate::schema::{Break, Line, Plain, Schema, Selected};
use uuid::Uuid;

pub struct Transform<'a> {
    edit: &'a mut dyn DocumentEdit,
    schema: &'a dyn Schema,
    selections: Vec<Range<usize>>,
}

impl Transform<'_> {
    pub fn selections(&self) -> &[Range<usize>] {
        &self.selections
    }

    pub fn document(&self) -> &dyn DocumentRead {
        self.edit.document()
    }

    pub fn formats(&self) -> Option<Arc<Formats>> {
        self.edit.document().formats()
    }

    pub fn replace(&mut self, range: Range<usize>, text: &[u8]) {
        self.edit.replace(range.start, range.len(), text);
    }

    pub fn set_mark(&mut self, range: Range<usize>, key: &Name, value: Option<Value>) {
        let expand = self.schema.expand(key.as_str());
        self.edit.format(range, &inline(key, expand, value));
    }

    pub fn set_block(&mut self, range: Range<usize>, key: &Name, value: Option<Value>) {
        self.edit.format(range, &block(key, value));
    }
}

fn inline(key: &Name, expand: Expand, value: Option<Value>) -> Change {
    Change {
        scope: Scope::Inline,
        expand,
        key: key.clone(),
        value,
    }
}

fn block(key: &Name, value: Option<Value>) -> Change {
    Change {
        scope: Scope::Block,
        expand: Expand::After,
        key: key.clone(),
        value,
    }
}

fn inherited(
    schema: &dyn Schema,
    read: &dyn DocumentRead,
    formats: &Formats,
    index: usize,
    len: usize,
) -> MarkSet {
    let byte = |at: usize| read.slice(at..at + 1).first().copied();
    let next = index + len;
    let paragraph_start = index == 0 || byte(index - 1) == Some(b'\n');
    let following = byte(next);
    let after = formats.marks_at(next).filter(|_| following.is_some());
    let marks = match following {
        Some(byte) if paragraph_start && byte != b'\n' => after,
        _ => index
            .checked_sub(1)
            .and_then(|before| formats.marks_at(before)),
    };
    let Some(marks) = marks else {
        return MarkSet::default();
    };
    MarkSet::new(
        marks
            .iter()
            .filter(|(key, value)| {
                schema.expand(key.as_str()) == Expand::After
                    || after.is_some_and(|after| after.has(key.as_str(), value))
            })
            .map(|(key, value)| (key.clone(), value.clone())),
    )
}

pub(super) fn replace(
    edit: &mut dyn DocumentEdit,
    schema: &dyn Schema,
    index: usize,
    removed: usize,
    insert: &[u8],
    typed: Option<MarkSet>,
) {
    if let Some(kept) = joined_block(edit, index, removed) {
        keep_block(edit, index + removed, &kept);
    }
    edit.replace(index, removed, insert);
    conform_inserted(edit, schema, index, insert, typed);
}

/// The marks over `range` as a fragment carries them: inline runs joined
/// where a key and value continue, and the props of each line starting in it.
pub(super) fn copied_marks(
    formats: &Formats,
    schema: &dyn Schema,
    range: Range<usize>,
) -> Vec<TextMark> {
    let left = range.start;
    let mut marks: Vec<TextMark> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for (within, set) in formats.marks_in(range.clone()) {
        let mut continued = Vec::new();
        for (key, value) in set.iter() {
            let Some(value) = copied_value(schema, key, value) else {
                continue;
            };
            let held = open.iter().copied().find(|at| {
                let mark = &marks[*at];
                mark.range.end == within.start - left
                    && mark.key == key.as_str()
                    && mark.value == value
            });
            match held {
                Some(at) => {
                    marks[at].range.end = within.end - left;
                    continued.push(at);
                }
                None => {
                    continued.push(marks.len());
                    marks.push(TextMark {
                        range: within.start - left..within.end - left,
                        block: false,
                        key: key.as_str().to_owned(),
                        value,
                    });
                }
            }
        }
        open = continued;
    }
    for held in formats
        .blocks
        .iter()
        .filter(|held| held.start >= range.start && held.start < range.end)
    {
        for (key, value) in held.props.iter() {
            let Some(value) = copied_value(schema, key, value) else {
                continue;
            };
            marks.push(TextMark {
                range: held.start - left..held.end.min(range.end) - left,
                block: true,
                key: key.as_str().to_owned(),
                value,
            });
        }
    }
    marks
}

fn copied_value(schema: &dyn Schema, key: &Name, value: &Value) -> Option<MarkValue> {
    Some(match value {
        Value::Bool(value) => MarkValue::Bool(*value),
        Value::Int(value) => MarkValue::Int(*value),
        Value::Text(text) if schema.names_block(key.as_str()) => MarkValue::Block {
            id: Uuid::parse_str(text.as_str()).ok()?,
        },
        Value::Text(text) => MarkValue::Text(text.as_str().to_owned()),
        Value::Other(_) => return None,
    })
}

fn pasted_value(schema: &dyn Schema, key: &str, value: &MarkValue) -> Option<Value> {
    let names_block = schema.names_block(key);
    let value = match value {
        MarkValue::Bool(value) => Some(Value::Bool(*value)),
        MarkValue::Int(value) => Some(Value::Int(*value)),
        MarkValue::Text(text) => (!names_block).then(|| Value::text(text)),
        MarkValue::Block { id } => names_block.then(|| Value::text(&id.to_string())),
    }?;
    schema.admits(key, &value).then_some(value)
}

/// `at` within `inserted`, moved back to the start of its character when the
/// bytes are `utf8`, so a mark never splits one.
fn char_boundary(inserted: &[u8], utf8: bool, at: usize) -> usize {
    let mut at = at.min(inserted.len());
    if utf8 {
        while at > 0 && at < inserted.len() && inserted[at] & 0xc0 == 0x80 {
            at -= 1;
        }
    }
    at
}

/// Puts a fragment's `marks` on the bytes it just `inserted` at `at`, each
/// cut to whole characters. A block mark gives its props to the line it
/// starts only where it starts a line here too.
pub(super) fn paste_marks(
    edit: &mut dyn DocumentEdit,
    schema: &dyn Schema,
    at: usize,
    inserted: &[u8],
    marks: &[TextMark],
) {
    let utf8 = std::str::from_utf8(inserted).is_ok();
    for mark in marks {
        let Some(value) = pasted_value(schema, &mark.key, &mark.value) else {
            continue;
        };
        let start = at + char_boundary(inserted, utf8, mark.range.start);
        let end = at + char_boundary(inserted, utf8, mark.range.end);
        let key = Name::new(&mark.key);
        if mark.block {
            let line_start =
                start == 0 || edit.document().slice(start - 1..start).first() == Some(&b'\n');
            if line_start {
                edit.format(start..start, &block(&key, Some(value)));
            }
        } else if start < end {
            let expand = schema.expand(&mark.key);
            edit.format(start..end, &inline(&key, expand, Some(value)));
        }
    }
}

fn joined_block(edit: &dyn DocumentEdit, index: usize, removed: usize) -> Option<MarkSet> {
    let read = edit.document();
    if removed == 0 || !read.slice(index..index + removed).contains(&b'\n') {
        return None;
    }
    Some(read.formats()?.block_at(index)?.props.clone())
}

fn keep_block(edit: &mut dyn DocumentEdit, last: usize, kept: &MarkSet) {
    let Some(now) = edit
        .document()
        .formats()
        .and_then(|formats| formats.block_at(last).map(|block| block.props.clone()))
    else {
        return;
    };
    for (key, value) in differing(kept, &now) {
        edit.format(last..last, &block(&key, value));
    }
}

/// What must be set where `now` is for it to be `wanted`.
fn differing(wanted: &MarkSet, now: &MarkSet) -> Vec<(Name, Option<Value>)> {
    let keys = wanted.iter().chain(now.iter()).map(|(key, _)| key.clone());
    let mut keys: Vec<Name> = keys.collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .map(|key| (wanted.get(key.as_str()).cloned(), key))
        .filter(|(value, key)| now.get(key.as_str()) != value.as_ref())
        .map(|(value, key)| (key, value))
        .collect()
}

/// The formats of a line, which it keeps as it is carried: a format covers a stretch of the
/// text, so a line carried out of one would lose it, and one carried into it gain it.
pub(super) struct Worn {
    len: usize,
    block: MarkSet,
    runs: Vec<(Range<usize>, MarkSet)>,
}

impl Worn {
    pub(super) fn of(formats: &Formats, line: LineRange) -> Self {
        let within = |run: Range<usize>| run.start - line.start..run.end - line.start;
        let runs = formats.marks_in(line.start..line.end);
        Self {
            len: line.end - line.start,
            block: formats
                .block_at(line.start)
                .map(|held| held.props.clone())
                .unwrap_or_default(),
            runs: runs
                .map(|(run, marks)| (within(run), marks.clone()))
                .collect(),
        }
    }

    /// Makes it an item `by` levels deeper in its list.
    pub(super) fn deepen(&mut self, schema: &dyn Schema, by: isize) {
        if let Some(block) = deepened(schema, &self.block, by) {
            self.block = block;
        }
    }
}

/// A line's `block` once it is an item `by` levels deeper in its list, if it can go that far. What
/// is no item stays as it is.
pub(super) fn deepened(schema: &dyn Schema, block: &MarkSet, by: isize) -> Option<MarkSet> {
    let mut block = block.clone();
    for _ in 0..by.unsigned_abs() {
        let Some((key, value)) = schema.indent(&block, by < 0) else {
            break;
        };
        if block.get(key.as_str()) == value.as_ref() {
            return None;
        }
        block = block.with(&key, value);
    }
    Some(block)
}

/// Gives the lines from `start` on the formats they are to have.
pub(super) fn wear(edit: &mut dyn DocumentEdit, schema: &dyn Schema, start: usize, worn: &[Worn]) {
    let Some(formats) = edit.document().formats() else {
        return;
    };
    let mut at = start;
    for line in worn {
        if let Some(now) = formats.block_at(at) {
            for (key, value) in differing(&line.block, &now.props) {
                edit.format(at..at, &block(&key, value));
            }
        }
        for (run, wanted) in &line.runs {
            for (range, now) in formats.marks_in(at + run.start..at + run.end) {
                for (key, value) in differing(wanted, now) {
                    let expand = schema.expand(key.as_str());
                    edit.format(range.clone(), &inline(&key, expand, value));
                }
            }
        }
        at += line.len + 1;
    }
}

fn conform_inserted(
    edit: &mut dyn DocumentEdit,
    schema: &dyn Schema,
    index: usize,
    insert: &[u8],
    typed: Option<MarkSet>,
) {
    if insert.is_empty() {
        return;
    }
    let Some(formats) = edit.document().formats() else {
        return;
    };
    let end = index + insert.len();
    let wanted =
        typed.unwrap_or_else(|| inherited(schema, edit.document(), &formats, index, insert.len()));
    let mut keys: Vec<Name> = wanted.iter().map(|(key, _)| key.clone()).collect();
    for (_, marks) in formats.marks_in(index..end) {
        keys.extend(marks.iter().map(|(key, _)| key.clone()));
    }
    keys.sort();
    keys.dedup();
    for key in keys {
        let value = wanted.get(key.as_str());
        let differs = formats
            .marks_in(index..end)
            .any(|(_, marks)| marks.get(key.as_str()) != value);
        if differs {
            let expand = schema.expand(key.as_str());
            edit.format(index..end, &inline(&key, expand, value.cloned()));
        }
    }
}

impl Core {
    pub fn set_schema(&mut self, schema: Arc<dyn Schema>) {
        self.schema = Some(schema);
        self.highlighter_language = None;
        self.sync_highlighter();
    }

    pub fn schema(&self) -> Arc<dyn Schema> {
        self.schema.clone().unwrap_or_else(|| Arc::new(Plain))
    }

    pub(super) fn forget_stale_typing(&mut self) {
        let Some((position, _)) = &self.typing else {
            return;
        };
        let Some(read) = self.document.read() else {
            return;
        };
        let at = position.resolve(&*read);
        let kept = match self.cursor_positions.as_slice() {
            [cursor] => {
                cursor.pos.anchor.resolve(&*read) == at && cursor.pos.focus.resolve(&*read) == at
            }
            _ => false,
        };
        drop(read);
        if !kept {
            self.typing = None;
        }
    }

    pub fn selected(&self) -> Option<Selected> {
        let read = self.document.read()?;
        let formats = read.formats()?;
        let document = &*read;
        let schema = self.schema();
        let cursor = self.cursor_positions.first()?;
        let range = resolve_selection(document, cursor.pos);
        let block = shared_block(&formats, range.left..range.right);
        if range.left == range.right
            && let Some((position, marks)) = &self.typing
            && position.resolve(document) == range.left
        {
            return Some(Selected {
                marks: marks.clone(),
                block,
            });
        }
        let mut shown = formats
            .marks_in(range.left..range.right)
            .filter(|(within, _)| {
                document
                    .slice(within.clone())
                    .iter()
                    .any(|byte| *byte != b'\n')
            })
            .map(|(_, marks)| marks.clone());
        let marks = match shown.next() {
            Some(first) => shown.fold(first, |shared, marks| shared.shared(&marks)),
            None => inherited(&*schema, document, &formats, range.left, 0),
        };
        Some(Selected { marks, block })
    }

    fn ranges(&self, blocks: bool) -> Vec<(Position, Position)> {
        let Some(read) = self.document.read() else {
            return Vec::new();
        };
        let document = &*read;
        self.cursor_positions
            .iter()
            .map(|cursor| resolve_selection(document, cursor.pos))
            .filter(|range| blocks || range.left < range.right)
            .map(|range| {
                (
                    Position::at(document, range.left),
                    Position::at(document, range.right),
                )
            })
            .collect()
    }

    fn rich(&self) -> bool {
        self.document
            .read()
            .is_some_and(|read| read.formats().is_some())
    }

    fn edit_rich(&mut self, edit: &mut dyn FnMut(&mut dyn DocumentEdit, &dyn Schema)) {
        let schema = self.schema();
        self.prepare_history_group(UndoClassification::AlwaysSplit);
        self.document
            .edit(self.cursor_positions.clone(), &mut |transaction| {
                edit(transaction, &*schema);
            });
        self.document.finish_history_group();
    }

    pub(super) fn set_mark(&mut self, key: &Name, value: Option<Value>) {
        let Some(selected) = self.selected() else {
            return;
        };
        let ranges = self.ranges(false);
        if ranges.is_empty() {
            let Some(caret) = self.cursor_positions.first().map(|cursor| cursor.pos.focus) else {
                return;
            };
            let caret = match self.document.read() {
                Some(read) => Position::at(&*read, caret.resolve(&*read)),
                None => return,
            };
            self.typing = Some((caret, selected.marks.with(key, value)));
            return;
        }
        self.typing = None;
        self.edit_rich(&mut |edit, schema| {
            let expand = schema.expand(key.as_str());
            for (start, end) in &ranges {
                let range = start.resolve(edit.document())..end.resolve(edit.document());
                edit.format(range, &inline(key, expand, value.clone()));
            }
        });
    }

    pub(super) fn set_block(&mut self, at: Option<Position>, key: &Name, value: Option<Value>) {
        if !self.rich() {
            return;
        }
        let ranges = match at {
            Some(at) => vec![(at, at)],
            None => self.ranges(true),
        };
        self.edit_rich(&mut |edit, _| {
            for (start, end) in &ranges {
                let range = start.resolve(edit.document())..end.resolve(edit.document());
                edit.format(range, &block(key, value.clone()));
            }
        });
    }

    pub(super) fn insert_void(&mut self, marks: &MarkSet) {
        if !self.rich() {
            return;
        }
        let ranges = self.ranges(true);
        let typing = self.typing.take().map(|(_, marks)| marks);
        let mut carets = Vec::new();
        self.edit_rich(&mut |edit, schema| {
            carets.clear();
            for (start, end) in &ranges {
                let start = start.resolve(edit.document());
                let end = end.resolve(edit.document());
                replace(
                    edit,
                    schema,
                    start,
                    end - start,
                    VOID.as_bytes(),
                    typing.clone(),
                );
                for (key, value) in marks.iter() {
                    let expand = schema.expand(key.as_str());
                    edit.format(
                        start..start + VOID.len(),
                        &inline(key, expand, Some(value.clone())),
                    );
                }
                carets.push(Position::at(edit.document(), start + VOID.len()));
            }
        });
        for (cursor, caret) in self.cursor_positions.iter_mut().zip(carets) {
            *cursor = CursorPosition::at(caret);
        }
    }

    pub(super) fn transform(&mut self, transform: fn(&mut Transform<'_>)) {
        if !self.rich() {
            return;
        }
        let selections: Vec<Range<usize>> = self
            .ranges(true)
            .into_iter()
            .filter_map(|(start, end)| {
                let read = self.document.read()?;
                Some(start.resolve(&*read)..end.resolve(&*read))
            })
            .collect();
        self.typing = None;
        self.edit_rich(&mut |edit, schema| {
            transform(&mut Transform {
                edit,
                schema,
                selections: selections.clone(),
            });
        });
    }

    pub(super) fn break_block(&mut self) -> bool {
        let Some(read) = self.document.read() else {
            return false;
        };
        let Some(formats) = read.formats() else {
            return false;
        };
        let document = DocumentView::new(&*read);
        let bytes = document.bytes();
        let schema = self.schema();
        let plans: Vec<(Position, usize, bool, Break)> = self
            .cursor_positions
            .iter()
            .map(|cursor| {
                let range = resolve_selection(&document, cursor.pos);
                let start = line_start(bytes, range.left);
                let end = line_end(bytes, range.right);
                let props = formats
                    .block_at(range.left)
                    .map(|block| block.props.clone())
                    .unwrap_or_default();
                let empty = start == end;
                let at_end = range.right == end;
                let above = start
                    .checked_sub(1)
                    .and_then(|end| formats.block_at(end))
                    .map(|block| (&block.props, block.start == block.end));
                let below = (end < bytes.len())
                    .then(|| formats.block_at(end + 1))
                    .flatten()
                    .map(|block| &block.props);
                let line = Line {
                    props: &props,
                    empty,
                    at_end,
                    above,
                    below,
                };
                (
                    Position::at(&document, range.left),
                    range.right - range.left,
                    range.left == start && !at_end,
                    schema.on_break(&line),
                )
            })
            .collect();
        drop(document);
        drop(read);
        let typing = self.typing.take();
        let mut carets = Vec::new();
        self.edit_rich(&mut |edit, schema| {
            carets.clear();
            for (position, removed, at_start, plan) in &plans {
                let at = position.resolve(edit.document());
                match plan {
                    Break::Lift(changes) => {
                        for (key, value) in changes {
                            edit.format(at..at, &block(key, value.clone()));
                        }
                        carets.push(Position::at(edit.document(), at));
                    }
                    Break::Exit(keys) => {
                        let line = at - 1;
                        replace(edit, schema, line, 1, b"", None);
                        for key in keys {
                            edit.format(line..line, &block(key, None));
                        }
                        carets.push(Position::at(edit.document(), line));
                    }
                    Break::Split { reset } => {
                        let typed = typing
                            .as_ref()
                            .filter(|(caret, _)| caret.resolve(edit.document()) == at)
                            .map(|(_, marks)| marks.clone());
                        replace(edit, schema, at, *removed, b"\n", typed);
                        let next = at + 1;
                        let emptied = if *at_start { at } else { next };
                        let props = edit
                            .document()
                            .formats()
                            .and_then(|formats| {
                                formats.block_at(emptied).map(|block| block.props.clone())
                            })
                            .unwrap_or_default();
                        for key in reset.iter().filter(|key| props.get(key.as_str()).is_some()) {
                            edit.format(emptied..emptied, &block(key, None));
                        }
                        carets.push(Position::at(edit.document(), next));
                    }
                }
            }
        });
        if let ([caret], Some((_, marks))) = (carets.as_slice(), typing) {
            self.typing = Some((*caret, marks));
        }
        for (cursor, caret) in self.cursor_positions.iter_mut().zip(carets) {
            *cursor = CursorPosition::at(caret);
        }
        true
    }

    pub(super) fn open_line_past_edge(&mut self, direction: UDDirection) -> bool {
        let [cursor] = self.cursor_positions.as_slice() else {
            return false;
        };
        let Some(read) = self.document.read() else {
            return false;
        };
        let Some(formats) = read.formats() else {
            return false;
        };
        let edge = match direction {
            UDDirection::Up => 0,
            UDDirection::Down => read.len(),
        };
        let range = resolve_selection(&*read, cursor.pos);
        let styled = formats
            .block_at(edge)
            .is_some_and(|block| !block.props.is_empty());
        drop(read);
        if range.left != edge || range.right != edge || !styled {
            return false;
        }
        self.typing = None;
        let mut caret = None;
        self.edit_rich(&mut |edit, schema| {
            let (at, opened) = match direction {
                UDDirection::Up => (0, 0),
                UDDirection::Down => (edit.document().len(), edit.document().len() + 1),
            };
            replace(edit, schema, at, 0, b"\n", Some(MarkSet::default()));
            let props = edit
                .document()
                .formats()
                .and_then(|formats| formats.block_at(opened).map(|block| block.props.clone()))
                .unwrap_or_default();
            for (key, _) in props.iter() {
                edit.format(opened..opened, &block(key, None));
            }
            caret = Some(Position::at(edit.document(), opened));
        });
        if let Some(caret) = caret {
            self.cursor_positions = vec![CursorPosition::at(caret)];
        }
        true
    }

    pub(super) fn lift_at_block_start(&mut self) -> bool {
        let [cursor] = self.cursor_positions.as_slice() else {
            return false;
        };
        let Some(read) = self.document.read() else {
            return false;
        };
        let Some(formats) = read.formats() else {
            return false;
        };
        let document = DocumentView::new(&*read);
        let range = resolve_selection(&document, cursor.pos);
        if range.left != range.right || line_start(document.bytes(), range.left) != range.left {
            return false;
        }
        let props = formats
            .block_at(range.left)
            .map(|block| block.props.clone())
            .unwrap_or_default();
        let previous = range
            .left
            .checked_sub(1)
            .and_then(|end| formats.block_at(end))
            .map(|block| &block.props);
        let keys = self.schema().lift_on_backspace(&props, previous);
        if keys.is_empty() {
            return false;
        }
        let at = Position::at(&document, range.left);
        drop(document);
        drop(read);
        self.edit_rich(&mut |edit, _| {
            let at = at.resolve(edit.document());
            for key in &keys {
                edit.format(at..at, &block(key, None));
            }
        });
        true
    }

    pub(super) fn indent_blocks(&mut self, outdent: bool) -> bool {
        let read = self.document.read();
        if read.is_none_or(|read| read.formats().is_none()) {
            return false;
        }
        let whole = self.touched_whole();
        let Some(read) = self.document.read() else {
            return false;
        };
        let Some(formats) = read.formats() else {
            return false;
        };
        let document = DocumentView::new(&*read);
        let schema = self.schema();
        let by = if outdent { -1 } else { 1 };
        let mut listed = false;
        let mut changes: Vec<(Position, Name, Option<Value>)> = Vec::new();
        for lines in whole {
            let blocks = formats.blocks.get(lines).unwrap_or_default();
            listed |= blocks
                .iter()
                .any(|held| schema.indent(&held.props, outdent).is_some());
            let deeper = blocks
                .iter()
                .map(|held| deepened(&*schema, &held.props, by));
            // All of an item goes, or none.
            let Some(deeper) = deeper.collect::<Option<Vec<_>>>() else {
                continue;
            };
            for (held, deeper) in blocks.iter().zip(&deeper) {
                let at = Position::at(&document, held.start);
                let changed = differing(deeper, &held.props).into_iter();
                changes.extend(changed.map(|(key, value)| (at, key, value)));
            }
        }
        drop(document);
        drop(read);
        if !listed {
            return false;
        }
        if changes.is_empty() {
            return true;
        }
        self.edit_rich(&mut |edit, _| {
            for (at, key, value) in &changes {
                let at = at.resolve(edit.document());
                edit.format(at..at, &block(key, value.clone()));
            }
        });
        true
    }
}

fn shared_block(formats: &Formats, range: Range<usize>) -> MarkSet {
    let mut touched = formats
        .blocks
        .iter()
        .filter(|block| block.end >= range.start && block.start <= range.end)
        .map(|block| block.props.clone());
    match touched.next() {
        Some(first) => touched.fold(first, |shared, props| shared.shared(&props)),
        None => MarkSet::default(),
    }
}
