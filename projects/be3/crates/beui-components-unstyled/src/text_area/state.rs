use be_lib_window_system::clip::Clip;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use beui_text_editor_core::{
    CopyMode, Core, CursorHorizontalPositionMetric, CursorLeftRightStop, CursorPosition,
    EditorCommand, FindDirection, FindStatus, Fold, Formats, Lines, MarkdownCommand, Position,
    RowStep, Schema, Selected, SyntaxHighlight, TextFragment, TextIndentation, TextLanguage,
    UDDirection, VerticalMoveMode, VisualRows,
};

use beui_view::reactive::*;
use beui_view::types::CaretHandle;
use beui_view::types::Color;
use beui_view::types::FontId;
use beui_view::types::SpanStyle;
use beui_view::types::{Piece, RichOptions};
use beui_view::types::{Pos2, Rect, Vec2};

use super::geometry::DocumentGeometry;
use super::rows::{Prose, RowInputs, RowOptions, build_row};
use crate::secrets::Copies;

/// Where a text area is scrolled to, as a place in the text: the line at the top of the view,
/// by the byte it starts at, and how far into that line the view begins. A width or font change
/// that rewraps lines keeps that line at the top, where a pixel offset would not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollAnchor {
    pub line_start: usize,
    pub within: f32,
}

pub struct ProseLine<L> {
    pub layout: L,
    pub quote: usize,
}

#[derive(Clone, Copy)]
pub enum Grab {
    /// The end of the selection across from the one at `fixed`.
    Selection {
        fixed: Position,
        handle: CaretHandle,
    },
    Caret,
}

#[derive(Default)]
pub struct Snapshot {
    pub loaded: bool,
    pub revision: u64,
    pub bytes: Arc<[u8]>,
    pub lines: Rc<Lines>,
    pub language: TextLanguage,
    pub folds: Vec<Fold>,
    pub highlight: Option<SyntaxHighlight>,
    pub formats: Option<Arc<Formats>>,
}

impl Snapshot {
    fn of(core: &mut Core) -> Self {
        let highlight = core.highlight();
        let bytes = highlight.bytes().unwrap_or_else(|| read_bytes(core).into());
        let language = core.language();
        let read = core.document().read();
        let formats = (read.as_ref())
            .filter(|_| language == TextLanguage::RichText)
            .and_then(|read| read.formats());
        Self {
            loaded: read.is_some(),
            revision: core.document().revision(),
            lines: core.lines(),
            bytes,
            language,
            folds: core.folds(),
            highlight: Some(highlight),
            formats,
        }
    }

    pub fn highlight(&self) -> &SyntaxHighlight {
        self.highlight
            .as_ref()
            .expect("a snapshot is only read once it has been filled in")
    }

    /// Whether lines are hidden under `line`.
    pub fn collapsed(&self, line: usize) -> bool {
        let mut folds = self.folds.iter();
        folds.any(|fold| fold.line == line)
    }
}

/// What the area's view publishes about where it drew the text. As [`VisualRows`] it
/// answers for the rows a caret moves through, in unscaled pixels from the canvas's
/// left edge.
pub trait AreaGeometry: VisualRows {
    fn caret_rect(&self, byte: usize) -> Option<Rect>;
    /// `byte` where a caret there is in view, else the start of the first row all of which is.
    fn in_view(&self, byte: usize) -> Option<usize>;
    fn index_at(&self, pos: Pos2) -> Option<usize>;
    /// Asks for the toolbar over what a finger selected, or at the caret it set.
    fn show_toolbar(&self);
}

#[derive(Clone, Default)]
pub struct TextAreaLayout {
    geometry: Option<Rc<dyn AreaGeometry>>,
}

impl TextAreaLayout {
    pub fn new(geometry: Rc<dyn AreaGeometry>) -> Self {
        Self {
            geometry: Some(geometry),
        }
    }

    pub fn caret_rect(&self, byte: usize) -> Option<Rect> {
        self.geometry.as_ref()?.caret_rect(byte)
    }

    /// `byte` where a caret there is in view, else the start of the first row all of which is.
    pub fn in_view(&self, byte: usize) -> Option<usize> {
        self.geometry.as_ref()?.in_view(byte)
    }

    pub fn index_at(&self, pos: Pos2) -> Option<usize> {
        self.geometry.as_ref()?.index_at(pos)
    }

    pub(crate) fn show_toolbar(&self) {
        if let Some(geometry) = &self.geometry {
            geometry.show_toolbar();
        }
    }
}

impl VisualRows for TextAreaLayout {
    fn caret_x(&self, index: usize) -> Option<f32> {
        self.geometry.as_ref()?.caret_x(index)
    }

    fn step(&self, index: usize, direction: UDDirection, x: f32) -> RowStep {
        match &self.geometry {
            Some(geometry) => geometry.step(index, direction, x),
            None => RowStep::Unknown,
        }
    }
}

impl PartialEq for TextAreaLayout {
    fn eq(&self, other: &Self) -> bool {
        match (&self.geometry, &other.geometry) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Find {
    pub open: Signal<bool>,
    pub query: Signal<String>,
    pub replacement: Signal<String>,
    pub case_sensitive: Signal<bool>,
    pub show_replace: Signal<bool>,
    /// Counts what asked for the find bar: each has its query focused and selected.
    pub asked: Signal<u64>,
}

impl Find {
    fn new() -> Self {
        let open = create_signal(false);
        let query = create_signal(String::new());
        let replacement = create_signal(String::new());
        let case_sensitive = create_signal(false);
        let show_replace = create_signal(false);
        let asked = create_signal(0);
        Self {
            open,
            query,
            replacement,
            case_sensitive,
            show_replace,
            asked,
        }
    }
}

/// Where the cursors are: what `TextAreaState::cursors` holds, so its readers wake when a
/// cursor moves or the composition changes, and only then.
#[derive(Clone, Default, PartialEq)]
pub struct Cursors {
    pub positions: Vec<CursorPosition>,
    /// Each cursor's anchor and focus as byte indices.
    pub indices: Vec<(Option<usize>, Option<usize>)>,
    pub composition: Option<std::ops::Range<usize>>,
}

/// What a text area is asked to bring into view.
#[derive(Clone, Copy)]
pub(super) enum Reveal {
    /// The caret, as little as shows it.
    Caret,
    /// The caret, which was in sight until there was less room, at once.
    Kept,
    /// A place in the text, to the middle.
    Middle(Position),
}

/// A toolbar asked for: where it shows, unless it is away for now, and the cursors it was asked at,
/// which stay the same as others edit around them.
#[derive(PartialEq)]
struct AskedToolbar {
    at: Option<Rect>,
    cursors: Vec<CursorPosition>,
}

/// How a line is selected whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineSelection {
    /// It is all that is selected, with its newline or without.
    Alone,
    /// In a selection of more, or beside others.
    Among,
}

struct Inner {
    core: RefCell<Core>,
    snapshot: RefCell<Snapshot>,
    find: Find,
    canvas: NodeRef,
    selecting: Cell<bool>,
    copies: Cell<Copies>,
    touch_mode: Signal<bool>,
    caret_handle: Signal<bool>,
    toolbar: Signal<Option<AskedToolbar>>,
    /// Where the keys last moved a line to, for a screen reader.
    said: Signal<String>,
    grab: Cell<Option<Grab>>,
    grab_offset: Cell<Vec2>,
    tab_released: Cell<bool>,
    /// What was last asked to be brought into view.
    reveal: Cell<Option<Reveal>>,
    scroll_to: Cell<Option<ScrollAnchor>>,
    scrolled: Signal<Option<ScrollAnchor>>,
    reveals: Trigger,
    focus_pending: Signal<bool>,
    typing_on: Signal<bool>,
    content: Trigger,
    language: Signal<TextLanguage>,
    indentation: Signal<TextIndentation>,
    cursors: Signal<Cursors>,
    /// Whether somebody put the caret where it is, or changed the text with it.
    placed: Signal<bool>,
    selected: Signal<Option<Selected>>,
    rows_built: Cell<u64>,
    layout: Signal<TextAreaLayout>,
}

fn from_the_start(mut core: Core) -> Core {
    let start = core.position(0);
    core.execute_command(EditorCommand::SetSelection {
        anchor: start,
        focus: start,
    });
    core
}

/// The lines of `document`, which has loaded, as a text area shows them in `prose`, for one that paints
/// them without an area. Each is laid out by `lay_out`, up to the first it gives none for.
pub fn lay_out_prose<L>(
    document: Arc<dyn beui_text_editor_core::Document>,
    schema: Arc<dyn Schema>,
    font_size: f32,
    prose: Prose,
    wrap_width: f32,
    color: Color,
    geometry: DocumentGeometry,
    pixels_per_point: f32,
    square: f32,
    mut lay_out: impl FnMut(&[Piece], RichOptions) -> Option<L>,
) -> Vec<ProseLine<L>> {
    let mut core = Core::new(document);
    core.set_schema(schema);
    let snapshot = Snapshot::of(&mut core);
    let options = RowOptions {
        body_size: font_size,
        pixels_per_point,
        mask: false,
        single_line: false,
        prose: Some(prose),
        geometry,
        code_padding: 0.0,
    };
    let font = FontId::proportional(font_size).weight(prose.weight);
    let wrap = match prose.wrap {
        true => wrap_width.max(1.0),
        false => f32::INFINITY,
    };
    let mut lines = Vec::new();
    for (line, range) in snapshot.lines.ranges().enumerate() {
        let inputs = RowInputs {
            snapshot: &snapshot,
            widgets: &[],
            composition: None,
            options,
            placeholder: None,
            columns: None,
            collapsed: snapshot.collapsed(line),
        };
        let row = build_row(&inputs, range);
        let quote = row.look.quote;
        let options = RichOptions {
            wrap_width: (wrap - quote as f32 * square).max(1.0),
            padding: options.padding(),
            style: SpanStyle::new(font, color),
            hang: row.hang,
            anywhere: false,
        };
        let Some(layout) = lay_out(&row.pieces(Vec2::splat(square), color), options) else {
            break;
        };
        lines.push(ProseLine { layout, quote });
    }
    lines
}

#[derive(Clone, Copy, PartialEq)]
pub struct TextAreaState(Stored<Inner>);

impl TextAreaState {
    pub fn new(document: Arc<dyn beui_text_editor_core::Document>) -> Self {
        Self::from_core(Core::new(document))
    }

    pub fn with_schema(
        document: Arc<dyn beui_text_editor_core::Document>,
        schema: Arc<dyn Schema>,
    ) -> Self {
        let mut core = Core::new(document);
        core.set_schema(schema);
        Self::from_core(core)
    }

    fn from_core(core: Core) -> Self {
        let core = from_the_start(core);
        let language = create_signal(core.language());
        let indentation = create_signal(core.indentation());
        let content = create_trigger();
        let cursors = create_signal(Cursors::default());
        let layout = create_signal(TextAreaLayout::default());
        let reveals = create_trigger();
        let scrolled = create_signal(None);
        let focus_pending = create_signal(false);
        let typing_on = create_signal(false);
        let touch_mode = create_signal(false);
        let caret_handle = create_signal(false);
        let toolbar = create_signal(None);
        let selected = create_signal(None);
        let state = Self(store(Inner {
            core: RefCell::new(core),
            snapshot: RefCell::new(Snapshot::default()),
            find: Find::new(),
            canvas: NodeRef::new(),
            selecting: Cell::new(false),
            copies: Cell::default(),
            touch_mode,
            caret_handle,
            toolbar,
            grab: Cell::new(None),
            grab_offset: Cell::new(Vec2::ZERO),
            said: create_signal(String::new()),
            tab_released: Cell::new(false),
            reveal: Cell::new(None),
            scroll_to: Cell::new(None),
            scrolled,
            reveals,
            focus_pending,
            typing_on,
            content,
            language,
            indentation,
            cursors,
            placed: create_signal(false),
            selected,
            rows_built: Cell::new(0),
            layout,
        }));
        state.sync();
        state
    }

    /// Shows `document` as one newly opened: with nothing to undo of the last, the caret at its start
    /// and the find bar closed.
    pub fn open(&self, document: Arc<dyn beui_text_editor_core::Document>) {
        let inner = self.0.value();
        let mut core = Core::new(document);
        {
            let last = inner.core.borrow();
            core.config = last.config.clone();
            core.set_schema(last.schema());
        }
        inner.core.replace(from_the_start(core));
        inner.snapshot.replace(Snapshot::default());
        inner.find.open.set(false);
        inner.placed.set(false);
        self.sync();
    }

    pub fn with_core<R>(&self, read: impl FnOnce(&Core) -> R) -> R {
        self.0.with(|inner| read(&inner.core.borrow()))
    }

    pub fn with_core_mut<R>(&self, change: impl FnOnce(&mut Core) -> R) -> R {
        self.0.with(|inner| change(&mut inner.core.borrow_mut()))
    }

    pub fn execute(&self, command: EditorCommand<'_>) {
        let inner = self.0.value();
        let revision = || inner.core.borrow().document().revision();
        let before = revision();
        let cursors = || {
            inner
                .cursors
                .with_untracked(|cursors| cursors.positions.clone())
        };
        let stood = cursors();
        inner.core.borrow_mut().execute_command(command);
        self.sync();
        let edited = revision() != before;
        if edited || cursors() != stood {
            inner.placed.set(true);
        }
        if edited {
            self.hide_toolbar();
        }
    }

    /// Whether somebody put the caret where it is: one in a text just opened stands where nobody chose.
    pub fn placed(&self) -> ReadSignal<bool> {
        self.0.value().placed.read_only()
    }

    /// Puts the caret at `byte` for a text nobody placed it in yet, which counts as nobody still.
    pub fn start_at(&self, byte: usize) {
        self.select(byte..byte);
        self.0.value().placed.set(false);
    }

    /// Moves every caret a row up or down through the rows the area shows, so a
    /// wrapped line is crossed a row at a time. Carets whose rows are not laid out
    /// move by source line.
    pub fn move_by_row(&self, direction: UDDirection, mode: VerticalMoveMode) {
        let layout = self.0.with(|inner| inner.layout.get_untracked());
        self.execute(EditorCommand::MoveCursorUpDown {
            direction,
            mode,
            metric: CursorHorizontalPositionMetric::Screen(&layout),
            stop: CursorLeftRightStop::UnicodeGraphemeCluster,
        });
    }

    pub(super) fn set_copies(&self, copies: Copies) {
        self.0.value().copies.set(copies);
    }

    /// The selection as a text fragment; a cut also removes it.
    pub fn copy(&self, mode: CopyMode) -> TextFragment {
        let inner = self.0.value();
        let fragment = inner.core.borrow_mut().copy(mode);
        self.sync();
        fragment
    }

    /// Puts the selection on the clipboard as a text fragment, the
    /// `text/html` its schema writes from it, and its plain text; a cut also
    /// removes it. Nothing happens without one.
    pub fn copy_to_clipboard(&self, mode: CopyMode) {
        let fragment = self.copy(mode);
        if !fragment.is_empty() {
            let schema = self.schema();
            let html = fragment
                .schema
                .as_ref()
                .and(schema.html())
                .and_then(|html| html.to_html(&fragment));
            let copies = self.0.value().copies.get();
            copies.copy(Clip::items(fragment.items(html)));
        }
    }

    /// Like [`Self::sync`], and also ends the undo group (`Core::end_undo_group`).
    pub fn end_undo_group(&self) {
        let inner = self.0.value();
        inner.core.borrow_mut().end_undo_group();
        self.sync();
    }

    /// Republishes what the area shows from the `Core`. The area does this after its
    /// own commands; nothing polls the document, so code that changes it from
    /// behind (adopting a remote edit) calls this.
    pub fn sync(&self) {
        self.sync_document();
        self.sync_cursors();
        self.sync_selected();
    }

    pub fn selected(&self) -> ReadSignal<Option<Selected>> {
        let inner = self.0.value();
        inner.selected.read_only()
    }

    pub fn schema(&self) -> Arc<dyn Schema> {
        self.with_core(Core::schema)
    }

    pub fn set_checked(&self, line_start: usize, checked: bool) {
        let rich = self.with_snapshot(|snapshot| snapshot.language == TextLanguage::RichText);
        let at = self.with_core(|core| core.position(line_start));
        let command = match rich {
            true => {
                let Some((key, value)) = self.schema().check(checked) else {
                    return;
                };
                EditorCommand::SetBlock {
                    at: Some(at),
                    key,
                    value,
                }
            }
            false => EditorCommand::Markdown(MarkdownCommand::ToggleCheckbox(at)),
        };
        self.execute(command);
    }

    fn sync_selected(&self) {
        let inner = self.0.value();
        let selected = inner.core.borrow().selected();
        inner.selected.set(selected);
    }

    /// Notified whenever the document's snapshot (its bytes, lines and formats) changes.
    pub fn content(&self) -> Trigger {
        self.0.value().content
    }

    pub fn rows_built(&self) -> u64 {
        self.0.with(|inner| inner.rows_built.get())
    }

    pub(super) fn count_row_built(&self) {
        self.0
            .with(|inner| inner.rows_built.set(inner.rows_built.get() + 1));
    }

    pub fn cursors(&self) -> ReadSignal<Cursors> {
        let inner = self.0.value();
        inner.cursors.read_only()
    }

    pub fn layout(&self) -> ReadSignal<TextAreaLayout> {
        let inner = self.0.value();
        inner.layout.read_only()
    }

    pub fn loaded(&self) -> bool {
        let inner = self.0.value();
        inner.snapshot.borrow().loaded
    }

    pub fn bytes(&self) -> Arc<[u8]> {
        self.0.with(|inner| inner.snapshot.borrow().bytes.clone())
    }

    pub fn language(&self) -> ReadSignal<TextLanguage> {
        self.0.with(|inner| inner.language.read_only())
    }

    pub fn indentation(&self) -> ReadSignal<TextIndentation> {
        self.0.with(|inner| inner.indentation.read_only())
    }

    pub fn selection_ranges(&self) -> Vec<Range<usize>> {
        let inner = self.0.value();
        let core = inner.core.borrow();
        core.cursor_positions()
            .iter()
            .filter_map(|cursor| core.selection_range(cursor))
            .collect()
    }

    /// The input method's composing range as of the last sync. Read from what the
    /// area published rather than the `Core`, so memos the view recomputes while the
    /// core runs a command (asking the view for rows) never borrow it.
    pub fn composition(&self) -> Option<Range<usize>> {
        self.0.with(|inner| {
            inner
                .cursors
                .with_untracked(|cursors| cursors.composition.clone())
        })
    }

    pub fn caret_indices(&self) -> Vec<usize> {
        let inner = self.0.value();
        let core = inner.core.borrow();
        core.cursor_positions()
            .iter()
            .filter_map(|cursor| core.position_index(cursor.pos.focus))
            .collect()
    }

    pub fn select(&self, range: Range<usize>) {
        let (anchor, focus) =
            self.with_core(|core| (core.position(range.start), core.position(range.end)));
        self.execute(EditorCommand::SetSelection { anchor, focus });
    }

    /// How the line that `byte` is in is selected, if a selection holds the whole of it.
    pub fn line_selection(&self, byte: usize) -> Option<LineSelection> {
        self.cursors().track();
        self.content().track();
        let line = self.line_at(byte);
        let ranges = self.selection_ranges();
        let holds = |range: &Range<usize>| {
            !range.is_empty() && range.start <= line.start && range.end >= line.end
        };
        let held = ranges.iter().find(|range| holds(range))?;
        let alone = ranges.len() == 1 && held.start == line.start && held.end <= line.end + 1;
        Some(match alone {
            true => LineSelection::Alone,
            false => LineSelection::Among,
        })
    }

    pub(super) fn line_at(&self, byte: usize) -> Range<usize> {
        self.with_snapshot(|snapshot| {
            let line = snapshot.lines.range(snapshot.lines.line_of(byte));
            line.start..line.end
        })
    }

    pub fn selection_contains(&self, byte: usize) -> bool {
        self.selection_ranges()
            .iter()
            .any(|range| range.start < range.end && range.contains(&byte))
    }

    pub fn cursor_line_collapsed(&self) -> bool {
        let inner = self.0.value();
        let core = inner.core.borrow();
        let Some(cursor) = core.cursor_positions().first() else {
            return false;
        };
        let Some(focus) = core.position_index(cursor.pos.focus) else {
            return false;
        };
        let snapshot = inner.snapshot.borrow();
        let line = snapshot.lines.line_of(focus);
        snapshot.collapsed(line)
    }

    /// Brings the caret, which someone moved somewhere, into view.
    pub fn reveal_cursor(&self) {
        let inner = self.0.value();
        inner.reveal.set(Some(Reveal::Caret));
        self.request_reveal();
    }

    /// Keeps the caret in view as the text is typed in, pressed, or given another room: as
    /// `reveal_cursor`, but at once.
    pub fn keep_cursor(&self) {
        let inner = self.0.value();
        inner.reveal.set(Some(Reveal::Kept));
        self.request_reveal();
    }

    /// Brings `position` to the middle of the view, wherever the caret is, or the line it is
    /// folded away under.
    pub fn reveal(&self, position: Position) {
        let inner = self.0.value();
        inner.scroll_to.set(None);
        inner.reveal.set(Some(Reveal::Middle(position)));
        self.request_reveal();
    }

    /// Scrolls so `anchor` is at the top of the view once its text is laid out, in place of
    /// revealing the caret: how a reopened text goes back to where it was.
    pub fn scroll_to(&self, anchor: ScrollAnchor) {
        let inner = self.0.value();
        inner.scroll_to.set(Some(anchor));
        inner.reveal.set(None);
        self.request_reveal();
    }

    /// The anchor a `scroll_to` is still on its way to.
    pub fn pending_scroll(&self) -> Option<ScrollAnchor> {
        self.0.value().scroll_to.get()
    }

    pub(crate) fn take_scroll_to(&self) -> Option<ScrollAnchor> {
        self.0.value().scroll_to.take()
    }

    /// Where the view is scrolled to, once laid out; it holds still while a `scroll_to` is on its
    /// way, so it never reports the top of a text about to be scrolled elsewhere.
    pub fn scrolled(&self) -> ReadSignal<Option<ScrollAnchor>> {
        self.0.value().scrolled.read_only()
    }

    pub(crate) fn set_scrolled(&self, anchor: ScrollAnchor) {
        let inner = self.0.value();
        if inner.scroll_to.get().is_none() && inner.scrolled.get_untracked() != Some(anchor) {
            inner.scrolled.set(Some(anchor));
        }
    }

    fn request_reveal(&self) {
        let inner = self.0.value();
        inner.reveals.notify();
    }

    /// Asks the text area to take the keyboard. The request waits until a mounted text area
    /// takes it, so one made before the first mount still counts once.
    pub fn focus(&self) {
        let inner = self.0.value();
        inner.focus_pending.set(true);
    }

    /// `focus` for a person who goes on typing, back from what they chose elsewhere: the on-screen
    /// keyboard opens with it, on an area that otherwise waits for a tap (`keyboard_on_focus`).
    pub fn type_on(&self) {
        self.0.value().typing_on.set(true);
        self.focus();
    }

    /// Whether the focus the area has, or is to take, was asked for by `type_on`.
    pub(super) fn typing_on(&self) -> Signal<bool> {
        self.0.value().typing_on
    }

    /// Whether `focus` was asked since the text area last took a request, taking it: each
    /// request focuses once, so a text area mounted again later (a hidden view shown again)
    /// does not take the keyboard for a request an earlier mount handled. Reads tracked, so
    /// the effect calling it hears the next request.
    pub fn take_focus_request(&self) -> bool {
        let inner = self.0.value();
        let pending = inner.focus_pending.get();
        if pending {
            inner.focus_pending.set(false);
        }
        pending
    }

    pub fn reveals(&self) -> Trigger {
        self.0.value().reveals
    }

    pub fn canvas(&self) -> NodeRef {
        let inner = self.0.value();
        inner.canvas
    }

    pub(super) fn take_reveal(&self) -> Option<Reveal> {
        let inner = self.0.value();
        inner.reveal.take()
    }

    /// Where the text shows `position`: in its line, or at the end of the one it is folded away
    /// under. None in a text that has not heard yet of what it is at.
    pub(super) fn shown_at(&self, position: Position) -> Option<usize> {
        let byte = self.with_core(|core| core.heard_index(position))?;
        self.with_snapshot(|snapshot| {
            let line = snapshot.lines.line_of(byte);
            let mut folds = snapshot.folds.iter();
            let over = folds.find(|fold| fold.hidden().contains(&line));
            Some(over.map_or(byte, |fold| snapshot.lines.range(fold.line).end))
        })
    }

    pub fn with_snapshot<R>(&self, read: impl FnOnce(&Snapshot) -> R) -> R {
        let inner = self.0.value();
        read(&inner.snapshot.borrow())
    }

    pub fn publish_layout(&self, layout: TextAreaLayout) {
        let inner = self.0.value();
        inner.layout.set(layout);
    }

    /// Whether what is under `line` is folded, `None` where nothing is.
    pub fn fold_of(&self, line: usize) -> Option<bool> {
        let inner = self.0.value();
        let snapshot = inner.snapshot.borrow();
        let folds = line < snapshot.lines.count() && snapshot.lines.folds(line);
        folds.then(|| snapshot.folds.iter().any(|fold| fold.line == line))
    }

    pub fn selecting(&self) -> bool {
        let inner = self.0.value();
        inner.selecting.get()
    }

    pub fn set_selecting(&self, selecting: bool) {
        let inner = self.0.value();
        inner.selecting.set(selecting);
    }

    pub fn touch_mode(&self) -> ReadSignal<bool> {
        let inner = self.0.value();
        inner.touch_mode.read_only()
    }

    pub fn set_touch_mode(&self, touch: bool) {
        let inner = self.0.value();
        inner.touch_mode.set(touch);
    }

    pub fn caret_handle(&self) -> ReadSignal<bool> {
        let inner = self.0.value();
        inner.caret_handle.read_only()
    }

    pub fn release_tab(&self, released: bool) -> bool {
        let inner = self.0.value();
        inner.tab_released.replace(released)
    }

    pub fn set_caret_handle(&self, shown: bool) {
        let inner = self.0.value();
        inner.caret_handle.set(shown);
    }

    /// Whether the text's toolbar is asked for, over what a finger selected or at its caret,
    /// shown now or not. A request lapses as the cursors move or the area's own text changes.
    pub(crate) fn toolbar_asked(&self) -> bool {
        let inner = self.0.value();
        inner.toolbar.with(|asked| {
            let made_at = asked.as_ref().map(|asked| &asked.cursors);
            made_at.is_some_and(|made_at| inner.cursors.with(|now| now.positions == *made_at))
        })
    }

    /// Where the toolbar shows.
    pub(crate) fn toolbar(&self) -> Option<Rect> {
        let inner = self.0.value();
        let at = inner.toolbar.with(|asked| asked.as_ref()?.at)?;
        self.toolbar_asked().then_some(at)
    }

    /// Asks for the toolbar `at` a place, or with `None` for one that is to show later.
    pub(crate) fn ask_toolbar(&self, at: Option<Rect>) {
        let inner = self.0.value();
        let cursors = inner
            .cursors
            .with_untracked(|cursors| cursors.positions.clone());
        inner.toolbar.set(Some(AskedToolbar { at, cursors }));
    }

    pub(crate) fn hide_toolbar(&self) {
        self.0.value().toolbar.set(None);
    }

    pub(super) fn said(&self) -> ReadSignal<String> {
        self.0.value().said.read_only()
    }

    /// Runs `command`, which moves lines, and says where the first cursor's is then.
    pub(super) fn move_by_keys(&self, command: EditorCommand<'_>) {
        let place = || {
            self.with_core_mut(|core| {
                let caret = core.cursor_positions().first()?.pos.focus;
                let line = core.lines().line_of(core.position_index(caret)?);
                Some((line, core.list_item(line).map(|item| item.depth)))
            })
        };
        let before = place();
        self.execute(command);
        let Some((line, depth)) = place().filter(|after| Some(*after) != before) else {
            return;
        };
        let level = depth.map_or_else(String::new, |depth| format!(", level {}", depth + 1));
        let mut place = format!("Moved to line {}{level}", line + 1);
        let said = self.0.value().said;
        // Said again where it is the same place twice: only what changes is read.
        if said.with_untracked(|said| *said == place) {
            place.push('\u{a0}');
        }
        said.set(place);
    }

    pub(super) fn say_no_more(&self) {
        self.0.value().said.set(String::new());
    }

    pub fn grab(&self) -> Option<Grab> {
        let inner = self.0.value();
        inner.grab.get()
    }

    pub fn begin_grab(&self, grab: Grab, offset: Vec2) {
        let inner = self.0.value();
        inner.grab.set(Some(grab));
        inner.grab_offset.set(offset);
        inner.selecting.set(false);
    }

    pub fn end_grab(&self) -> Option<Grab> {
        let inner = self.0.value();
        inner.grab_offset.set(Vec2::ZERO);
        inner.grab.take()
    }

    pub fn grab_offset(&self) -> Vec2 {
        let inner = self.0.value();
        inner.grab_offset.get()
    }

    pub fn byte_at(&self, pos: Pos2) -> Option<usize> {
        let inner = self.0.value();
        inner.layout.get_untracked().index_at(pos)
    }

    pub fn find_open(&self) -> ReadSignal<bool> {
        let inner = self.0.value();
        inner.find.open.read_only()
    }

    pub fn find_status(&self) -> FindStatus {
        let inner = self.0.value();
        inner.content.track();
        inner.cursors.track();
        let query = inner.find.query.get();
        let case_sensitive = inner.find.case_sensitive.get();
        inner.core.borrow().find_status(&query, case_sensitive)
    }

    pub fn find_summary(&self) -> String {
        let inner = self.0.value();
        let query_empty = inner.find.query.with(String::is_empty);
        match (query_empty, self.find_status()) {
            (true, FindStatus { total: 0, .. }) => String::new(),
            (false, FindStatus { total: 0, .. }) => "No results".to_owned(),
            (
                _,
                FindStatus {
                    total,
                    current: Some(current),
                },
            ) => format!("{}/{total}", current + 1),
            (
                _,
                FindStatus {
                    total,
                    current: None,
                },
            ) => format!("0/{total}"),
        }
    }

    pub fn find_has_matches(&self) -> bool {
        self.find_status().total > 0
    }

    pub fn find_has_current(&self) -> bool {
        self.find_status().current.is_some()
    }

    pub fn set_find_query(&self, query: String) {
        let inner = self.0.value();
        inner.find.query.set(query);
        self.sync_find();
    }

    pub fn set_find_case_sensitive(&self, case_sensitive: bool) {
        let inner = self.0.value();
        inner.find.case_sensitive.set(case_sensitive);
        self.sync_find();
    }

    pub fn set_find_replacement(&self, replacement: String) {
        let inner = self.0.value();
        inner.find.replacement.set(replacement);
    }

    /// Opens the find bar for what is selected on one line, or has the open one ask anew: for
    /// that too when asked `from_text`, which has the focus, and for its query otherwise.
    pub fn open_find(&self, show_replace: bool, from_text: bool) {
        let inner = self.0.value();
        let was_open = inner.find.open.get_untracked();
        let selected = self.copy(CopyMode::Copy).plain_text();
        let taken = !selected.is_empty() && !selected.contains('\n');
        if taken && (from_text || !was_open) {
            inner.find.query.set(selected);
        } else if !was_open {
            inner.find.query.set(String::new());
        }
        inner.find.open.set(true);
        inner.find.show_replace.set(show_replace);
        inner.find.asked.update(|asked| *asked += 1);
        self.sync_find();
    }

    /// Closes the find bar, back to the text.
    pub fn leave_find(&self) {
        self.close_find();
        self.focus();
    }

    /// Closes the find bar where the text goes too, which asks for no focus.
    pub fn close_find(&self) {
        self.0.value().find.open.set(false);
    }

    fn sync_find(&self) {
        let inner = self.0.value();
        if !inner.find.open.get_untracked() {
            return;
        }
        let (query, case_sensitive) = self.query();
        let status = inner.core.borrow().find_status(&query, case_sensitive);
        if status.current.is_none() && status.total > 0 {
            self.execute(EditorCommand::Find {
                text: &query,
                case_sensitive,
                direction: FindDirection::Next,
            });
        }
        if status.total > 0 {
            self.reveal_cursor();
        }
    }

    pub fn find_step(&self, direction: FindDirection) {
        let inner = self.0.value();
        if !inner.find.open.get_untracked() {
            return;
        }
        let (query, case_sensitive) = self.query();
        self.execute(EditorCommand::Find {
            text: &query,
            case_sensitive,
            direction,
        });
        if inner
            .core
            .borrow()
            .find_status(&query, case_sensitive)
            .total
            > 0
        {
            self.reveal_cursor();
        }
    }

    pub fn replace_match(&self) {
        let inner = self.0.value();
        let (query, case_sensitive) = self.query();
        let replacement = inner.find.replacement.get_untracked();
        self.execute(EditorCommand::ReplaceMatch {
            text: &query,
            case_sensitive,
            replacement: replacement.as_bytes(),
        });
        self.reveal_cursor();
    }

    pub fn replace_all_matches(&self) {
        let inner = self.0.value();
        let (query, case_sensitive) = self.query();
        let replacement = inner.find.replacement.get_untracked();
        self.execute(EditorCommand::ReplaceAllMatches {
            text: &query,
            case_sensitive,
            replacement: replacement.as_bytes(),
        });
    }

    pub fn find(&self) -> Find {
        self.0.with(|inner| inner.find)
    }

    fn query(&self) -> (String, bool) {
        let inner = self.0.value();
        (
            inner.find.query.get_untracked(),
            inner.find.case_sensitive.get_untracked(),
        )
    }

    fn sync_document(&self) {
        let inner = self.0.value();
        let revision = inner.core.borrow().document().revision();
        let (folds, language, indentation) = {
            let core = inner.core.borrow();
            (core.folds(), core.language(), core.indentation())
        };
        inner.language.set(language);
        inner.indentation.set(indentation);
        let loaded = inner.core.borrow().document().read().is_some();
        {
            let snapshot = inner.snapshot.borrow();
            if snapshot.highlight.is_some()
                && snapshot.loaded == loaded
                && snapshot.revision == revision
                && snapshot.language == language
                && snapshot.folds == folds
            {
                return;
            }
        }
        let snapshot = Snapshot::of(&mut inner.core.borrow_mut());
        *inner.snapshot.borrow_mut() = snapshot;
        inner.content.notify();
    }

    fn sync_cursors(&self) {
        let inner = self.0.value();
        let cursors = {
            let core = inner.core.borrow();
            let positions = core.cursor_positions();
            let indices = positions
                .iter()
                .map(|cursor| {
                    (
                        core.position_index(cursor.pos.anchor),
                        core.position_index(cursor.pos.focus),
                    )
                })
                .collect();
            Cursors {
                positions: positions.to_vec(),
                indices,
                composition: core.composition(),
            }
        };
        inner.cursors.set(cursors);
    }
}

fn read_bytes(core: &Core) -> Vec<u8> {
    let Some(read) = core.document().read() else {
        return Vec::new();
    };
    read.slice(0..read.len()).into_owned()
}
