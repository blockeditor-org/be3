use crate::layer_policy::LayerPolicy;
use be_lib_stable_hash::HashMap;
use beui_view::types::Overflow;
use std::rc::Rc;

use crate::layer_stack::Overlay;
use beui_text_editor_core::{ListMarker, SynHlStyle};
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::types::Align;
use beui_view::types::Placement;
use beui_view::types::{FontFamily, FontId, TextAlign, TextLayout};
use beui_view::types::{Rect, Vec2};

use beui_view::primitives::*;
use beui_view::reactive::*;

use super::hooks::{
    CaretKind, MarkerKind, RowCaret, TextGutter, TextInline, TextInvisible, TextLeaf, TextLine,
    TextMarker, TextRow, TextSelection, WidgetHandle,
};
use super::rows::{
    Inline, InlineItem, LeafStyle, Row, RowInputs, RowKey, RowOptions, SpanKind, TableColumns,
    TextTone, build_row, line_range, row_key, table_columns,
};
use super::{Context, GUTTER_DIGITS, GeometryCell, Held, RowEntry};
use beui_view::types::{Align2, Extent};

#[component]
pub(super) fn Lines(cx: Context) -> NodeId {
    let canvas = cx.state.canvas();
    let fill = create_memo(move || Some(cx.view_height.get()));
    let list = cx.list;
    let keys = cx.visible;
    let top = create_memo(move || Some(cx.padding.get().top));
    let bottom = create_memo(move || match cx.prose.get() {
        Some(_) => Some(cx.padding.get().bottom),
        None => {
            let room = (cx.document.get().end_room - cx.padding.get().bottom).max(0.0);
            if !cx.scroll_past_end {
                return Some(room);
            }
            // Room for all but a line of the view below the last line, so it scrolls up to the
            // top.
            cx.font_size.track();
            cx.metrics.track();
            let line = untrack(|| cx.row_estimate());
            Some(room.max(cx.view_height.get() - line))
        }
    });
    let align = create_memo(move || match cx.prose.get() {
        Some(prose) => Align2::new(
            Align::Stretch,
            match prose.vertical_align {
                TextAlign::Start => Align::Start,
                TextAlign::Center => Align::Center,
                TextAlign::End => Align::End,
            },
        ),
        None => Align2::STRETCH,
    });
    let estimate = cx.row_estimate();
    // The line at the top of the view, or the one a `scroll_to` is on its way to, is the row
    // the list keeps in place while rows around it are measured anew, so it stays at the top.
    let reveals = cx.state.reveals();
    let anchor = create_memo(move || {
        reveals.track();
        cx.starts.track();
        let anchor = cx.state.scrolled().get();
        untrack(|| {
            let line_start = cx.state.pending_scroll().or(anchor)?.line_start;
            Some(cx.line_of(line_start))
        })
    });
    let lines = view! {
        <Frame
            @node_ref=&canvas
            height={move || Extent { min: fill.get(), ..Extent::INTRINSIC }}
            align={align}
        >
            <List spacing=0.0>
                <Frame height=top />
                <VirtualList
                    @node_ref=&list
                    value={keys}
                    item_size=estimate
                    anchor={anchor}
                >|line: ReadSignal<usize>|
                    <AreaRow cx={cx} line />
                </VirtualList>
                <Frame height=bottom />
            </List>
        </Frame>
    };
    cx.held.with(|held| {
        held.track(canvas.get());
        held.track(list.get());
    });
    let rows = last_rect(list.get());
    // The width is the rows' own extents, not where they are on screen: a text area moved or
    // panned while it is measured reports the same width, so a host fitting its box to it
    // settles in one pass.
    let content = create_memo(move || {
        let padding = cx.padding.get();
        let right = cx
            .extents
            .with(|extents| extents.values().copied().reduce(f32::max))?;
        let below = bottom.get().unwrap_or(0.0);
        let scale = tracked_scale(cx.held);
        Some(Vec2::new(
            right + padding.right,
            padding.top + rows.get().height() / scale + below,
        ))
    });
    create_effect(move || {
        if let Some(size) = content.get() {
            untrack(|| cx.on_content_size.call(size));
        }
    });
    lines
}

/// Where a row's text was laid out: its bounds on screen, and its width in its own units.
#[derive(Clone, Copy, PartialEq)]
struct Laid {
    bounds: Rect,
    width: f32,
}

impl Laid {
    const NONE: Self = Self {
        bounds: Rect::ZERO,
        width: 0.0,
    };
}

fn last_rect(node: NodeId) -> ReadSignal<Rect> {
    let measured = measure(node);
    let held = create_signal(Rect::ZERO);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            held.set(measured.rect);
        }
    });
    held.read_only()
}

pub(super) fn tracked_scale(held: Stored<Held>) -> f32 {
    held.with(|held| {
        held.rows_measured.track();
        let texts: Vec<TextGeometrySignal> = held.texts.borrow().values().copied().collect();
        texts
            .into_iter()
            .find_map(|text| text.get())
            .map_or(1.0, |text| text.scale())
    })
    .max(f32::EPSILON)
}

pub(super) fn scale_of(held: &Stored<Held>) -> f32 {
    held.with(|held| {
        held.rows
            .borrow()
            .values()
            .find_map(|entry| entry.text(held))
            .map_or(1.0, |text| text.scale())
    })
    .max(f32::EPSILON)
}

#[component]
pub(super) fn SingleLine(cx: Context) -> NodeId {
    let canvas = cx.state.canvas();
    let model = row_model(cx, || 0);
    let bounds = create_signal(Rect::ZERO);
    let geometry = GeometryCell::default();
    let text = create_memo(move || {
        let scale = tracked_scale(cx.held);
        let laid = bounds.get().size() / scale;
        cx.metrics.track();
        let body = lay_out_text(
            "",
            FontId::proportional(cx.font_size.get()),
            TextLayout::DEFAULT,
        )
        .map_or(0.0, |line| line.line_height());
        Vec2::new(laid.x, laid.y.max(body))
    });
    create_effect(move || cx.text_extent.set(text.get()));
    let canvas_height = create_memo(move || {
        let padding = cx.padding.get();
        text.get().y + padding.top + padding.bottom
    });
    let y = create_memo(move || {
        let padding = cx.padding.get();
        let line = text.get().y;
        let height = cx.view_height.get();
        match height > line + padding.top + padding.bottom {
            true => (height - line) / 2.0,
            false => padding.top,
        }
    });
    let text_height = create_memo(move || text.get().y);
    let built = view! {
        <Canvas
            @node_ref=&canvas
            width={move || {
                let padding = cx.padding.get();
                text.get().x + padding.left + padding.right + cx.geometry.get().caret_width
            }}
            height={canvas_height}
            scrolls_across=true
        >
            <CanvasItem
                x={move || cx.padding.get().left - cx.shift.get()}
                y={y}
                width={move || text.get().x + cx.geometry.get().caret_width}
                height={text_height}
            >
                <AreaText cx={cx} model={model} geometry bounds />
            </CanvasItem>
        </Canvas>
    };
    cx.held.with(|held| held.track(built));
    built
}

#[component]
fn AreaRow(cx: Context, line: ReadSignal<usize>) -> NodeId {
    let model = row_model(cx, move || line.get());
    let gutter = create_memo(move || Some(cx.gutter.get()));
    let look = create_memo(move || model.get().look.clone());
    let padding = create_memo(move || cx.padding.get());
    let block = create_memo(move || model.get().block);
    let renders = cx.block.is_some();
    let block_ref = NodeRef::new();
    let row = NodeRef::new();
    let text = GeometryCell::default();
    let fold = NodeRef::new();
    register_row(
        &cx,
        move || line.get(),
        &row,
        &text,
        &block_ref,
        &fold,
        model,
    );
    let id = cx.held.with(|held| {
        let id = held.registered.get() + 1;
        held.registered.set(id);
        id
    });
    let extents = cx.extents;
    on_cleanup(move || {
        if extents.is_alive() {
            extents.update(|extents| {
                extents.remove(&id);
            });
        }
    });
    let width = create_signal(0.0_f32);
    let bounds = move |laid: Laid| width.set(laid.width);
    let lines = view! {
        <List spacing=0.0>
            <RowText cx model text wrap=true on_bounds=bounds />
            <Dynamic
                value={move || block.get().filter(|_| renders).map(|(index, _)| index)}
                fallback=()
            >|index: usize| {
                let render = cx.block.expect("a block is only shown when the area renders them");
                let size = block.get_untracked().unwrap_or_default().1;
                view! {
                    <BlockSlot @node_ref=&block_ref render index size />
                }
            }</Dynamic>
        </List>
    };
    let line = TextLine {
        state: cx.state,
        line: create_memo(move || model.get().line),
        start: create_memo(move || model.get().start),
        look,
        padding,
        size: cx.font_size,
        document: cx.document,
        margin: cx.margin,
        outdent: create_memo(move || model.get().outdent),
        space: create_memo(move || model.get().space),
        table: create_memo(move || model.get().table.clone()),
        rule_short: create_memo(move || model.get().rule_short),
        rule_start: create_memo(move || model.get().rule_start),
        text: lines,
    };
    // How far right the row's text reaches from the area's left, in the area's own units: its
    // gutter, the line's indent (`TextLine::left`) and the text's own width.
    let (left, lead) = (line.left(), line.code_lead());
    create_effect(move || {
        let extent = cx.gutter.get() + left.get() + lead.get() + width.get();
        untrack(|| {
            extents.update(|extents| {
                extents.insert(id, extent);
            })
        });
    });
    let wrapped = cx.line.call(line);
    let built = view! {
        <Frame @node_ref=&row>
            <List direction=beui_view::types::Direction::Horizontal spacing=0.0>
                <Show value={move || cx.gutter.get() > 0.0}>
                    <Frame width=gutter>
                        {cx
                        .gutter_face
                        .expect("a gutter is only as wide as its face makes it")
                        .call(gutter_handle(cx, model, fold))}
                    </Frame>
                </Show>
                <ListItem grow=1.0>
                    <Frame>{wrapped}</Frame>
                </ListItem>
            </List>
        </Frame>
    };
    track_row(&cx, built);
    built
}

pub(super) fn track_row(cx: &Context, row: NodeId) {
    let held = cx.held;
    held.with(|held| held.track(row));
    on_cleanup(move || {
        held.try_with(|held| held.forget(row));
    });
}

#[component]
fn AreaText(
    cx: Context,
    model: Memo<Rc<Row>>,
    geometry: GeometryCell,
    bounds: Signal<Rect>,
) -> NodeId {
    let row = NodeRef::new();
    register_row(
        &cx,
        || 0,
        &row,
        &geometry,
        &NodeRef::new(),
        &NodeRef::new(),
        model,
    );
    let built = view! {
        <Frame @node_ref=&row>
            <RowText
                cx
                model
                text={geometry}
                wrap=false
                on_bounds={move |laid: Laid| bounds.set(laid.bounds)}
            />
        </Frame>
    };
    track_row(&cx, built);
    built
}

fn register_row(
    cx: &Context,
    line: impl Fn() -> usize + 'static,
    row: &NodeRef,
    geometry: &GeometryCell,
    block: &NodeRef,
    fold: &NodeRef,
    model: Memo<Rc<Row>>,
) {
    let held = cx.held;
    let (row, geometry, block, fold) = (*row, geometry.clone(), *block, *fold);
    create_binding(move || {
        let line = line();
        let id = held.with(|held| {
            let id = held.registered.get() + 1;
            held.registered.set(id);
            held.rows.borrow_mut().insert(
                line,
                RowEntry {
                    id,
                    row,
                    geometry: geometry.clone(),
                    model,
                    block,
                    fold,
                },
            );
            id
        });
        on_cleanup(move || {
            held.try_with(|held| {
                let mut rows = held.rows.borrow_mut();
                if rows.get(&line).is_some_and(|entry| entry.id == id) {
                    rows.remove(&line);
                }
            });
        });
    });
}

#[derive(Clone, PartialEq, Default)]
struct RowCursors {
    selection: Vec<std::ops::Range<usize>>,
    carets: Vec<usize>,
    anchor: Option<usize>,
    handles: Vec<(beui_view::types::CaretHandle, usize)>,
}

impl RowCursors {
    fn selects(&self, byte: usize) -> bool {
        self.selection.iter().any(|range| range.contains(&byte))
    }
}

fn row_cursors(cx: Context, model: Memo<Rc<Row>>) -> Memo<RowCursors> {
    let span = create_memo(move || {
        let row = model.get();
        (row.start, row.end)
    });
    create_memo(move || {
        cx.state.cursors().track();
        let (start, end) = span.get();
        let contains = |byte: &usize| *byte >= start && *byte <= end;
        let carets = cx.state.caret_indices();
        let touch = cx.state.touch_mode().get();
        let handles = match touch {
            true => {
                cx.state.caret_handle().track();
                cx.shift.track();
                untrack(|| cx.handles())
                    .into_iter()
                    .filter(|(_, byte)| contains(byte))
                    .collect()
            }
            false => Vec::new(),
        };
        RowCursors {
            selection: cx
                .state
                .selection_ranges()
                .into_iter()
                .filter(|range| range.start < range.end && range.start <= end && range.end > start)
                .map(|range| range.start.max(start)..range.end.min(end + 1))
                .collect(),
            anchor: carets.first().copied().filter(contains),
            carets: carets.into_iter().filter(contains).collect(),
            handles,
        }
    })
}

#[derive(Clone, PartialEq)]
struct RowEnv {
    metrics: (f32, u64),
    options: RowOptions,
}

const ROW_CACHE_LIMIT: usize = 1024;
const TABLE_CACHE_LIMIT: usize = 64;

#[derive(Default)]
pub(super) struct RowCache {
    env: Option<RowEnv>,
    rows: HashMap<u64, Vec<(RowKey, Rc<Row>)>>,
    count: usize,
    tables: HashMap<usize, (u64, Rc<TableColumns>)>,
}

impl RowCache {
    fn refresh(&mut self, env: &RowEnv) -> bool {
        if self.env.as_ref() == Some(env) {
            return false;
        }
        self.env = Some(env.clone());
        self.rows.clear();
        self.tables.clear();
        self.count = 0;
        true
    }

    fn table(
        &mut self,
        env: &RowEnv,
        revision: u64,
        start: usize,
        measure: impl FnOnce() -> TableColumns,
    ) -> Rc<TableColumns> {
        self.refresh(env);
        if self.tables.len() >= TABLE_CACHE_LIMIT {
            self.tables.clear();
        }
        match self.tables.get(&start) {
            Some((held, columns)) if *held == revision => Rc::clone(columns),
            _ => {
                let columns = Rc::new(measure());
                self.tables.insert(start, (revision, Rc::clone(&columns)));
                columns
            }
        }
    }

    fn find(&mut self, env: &RowEnv, key: &RowKey) -> Option<Rc<Row>> {
        if self.refresh(env) {
            return None;
        }
        self.rows
            .get(&bytes_hash(key.bytes()))?
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, row)| Rc::clone(row))
    }

    fn remember(&mut self, key: RowKey, row: Rc<Row>) {
        if self.count >= ROW_CACHE_LIMIT {
            self.rows.clear();
            self.count = 0;
        }
        self.count += 1;
        self.rows
            .entry(bytes_hash(key.bytes()))
            .or_default()
            .push((key, row));
    }
}

fn bytes_hash(bytes: &[u8]) -> u64 {
    use std::hash::BuildHasher;

    foldhash::fast::FixedState::with_seed(0).hash_one(bytes)
}

fn row_model(cx: Context, line: impl Fn() -> usize + 'static) -> Memo<Rc<Row>> {
    let content = cx.state.content();
    let code_padding = create_memo(move || {
        cx.margin
            .get()
            .code_padding(cx.font_size.get(), &cx.document.get())
    });
    create_memo(move || {
        content.track();
        let line = line();
        let starts = cx.starts.get();
        let widgets = cx.widgets.get();
        let composition = cx.composition.get();
        let placeholder = cx.placeholder.get();
        let env = RowEnv {
            metrics: cx.metrics.get(),
            options: RowOptions {
                body_size: cx.font_size.get(),
                mask: cx.masked.get(),
                single_line: cx.single_line,
                prose: cx.prose.get(),
                geometry: cx.document.get(),
                code_padding: code_padding.get(),
            },
        };
        cx.state.with_snapshot(|snapshot| {
            let (start, end, newline) =
                line_range(&snapshot.bytes, &starts, line).unwrap_or((0, 0, false));
            let placeholder = (snapshot.bytes.is_empty() && !placeholder.is_empty() && line == 0)
                .then_some(placeholder.as_str());
            if !snapshot.loaded || snapshot.highlight.is_none() {
                return Rc::new(Row {
                    line,
                    start,
                    end,
                    ..Row::default()
                });
            }
            let mut inputs = RowInputs {
                snapshot,
                widgets: &widgets,
                composition: composition.as_ref(),
                options: env.options,
                placeholder,
                columns: None,
            };
            let held = cx.held.value();
            if let Some(table) = snapshot.highlight().line_look(start).table {
                let columns =
                    held.row_cache
                        .borrow_mut()
                        .table(&env, snapshot.revision, table.start, || {
                            table_columns(&inputs, table.start)
                        });
                inputs.columns = Some(columns);
            }
            let key = row_key(&inputs, start, end, newline);
            if let Some(key) = &key
                && let Some(row) = held.row_cache.borrow_mut().find(&env, key)
            {
                return match row.line == line && row.start == start {
                    true => row,
                    false => Rc::new(row.moved(line, start)),
                };
            }
            cx.state.count_row_built();
            let row = Rc::new(build_row(&inputs, line, start, end, newline));
            if let Some(key) = key {
                held.row_cache.borrow_mut().remember(key, Rc::clone(&row));
            }
            row
        })
    })
}

#[component]
fn RowText(
    cx: Context,
    model: Memo<Rc<Row>>,
    text: GeometryCell,
    wrap: bool,
    on_bounds: Callback<Laid>,
) -> NodeId {
    let cursors = row_cursors(cx, model);
    let shown = cx.text.call(TextRow {
        font: create_memo(move || {
            FontId::proportional(cx.font_size.get())
                .bold(cx.prose.get().is_some_and(|prose| prose.bold))
        }),
        overflow: create_memo(move || {
            match wrap && cx.prose.get().is_none_or(|prose| prose.wrap) {
                true => Overflow::default(),
                false => Overflow::Visible,
            }
        }),
        align: create_memo(move || cx.prose.get().map(|prose| prose.align)),
        line_padding: create_memo(move || cx.line_padding()),
        hang: create_memo(move || model.get().hang),
        selections: create_memo(move || selections(cx, &model.get(), &cursors.get())),
        invisibles: create_memo(move || {
            let row = model.get();
            let cursors = cursors.get();
            row.invisibles
                .iter()
                .filter(|invisible| invisible.always || cursors.selects(invisible.source))
                .map(|invisible| TextInvisible {
                    range: invisible.display.clone(),
                    glyph: invisible.glyph,
                    font: invisible.font,
                })
                .collect::<Vec<_>>()
        }),
        carets: create_memo(move || carets(cx, &model.get(), &cursors.get())),
        cx,
        model,
        anchor: create_memo(move || {
            let row = model.get();
            cx.focused.track();
            cursors.get().anchor.map(|byte| row.to_display(byte))
        }),
    });
    text.set(Some(shown));
    let held = cx.held;
    held.with(|held| held.track_text(shown));
    on_cleanup(move || {
        held.try_with(|held| held.forget(shown));
    });
    let measured = measure_text(shown);
    let bounds = create_signal(Laid::NONE);
    create_effect(move || {
        if let Some(geometry) = measured.get() {
            let laid = geometry.bounds();
            bounds.set(Laid {
                bounds: laid,
                width: laid.width() / geometry.scale().max(f32::EPSILON),
            });
        }
    });
    create_effect(move || {
        let laid = bounds.get();
        untrack(|| on_bounds.call(laid));
    });
    shown
}

fn selections(cx: Context, row: &Row, cursors: &RowCursors) -> Vec<TextSelection> {
    let own = cursors.selection.iter().map(|range| TextSelection {
        range: row.display_range(range),
        remote: None,
    });
    let remote = cx.remote_cursors.get();
    let others = remote
        .iter()
        .filter(|remote| {
            let range = &remote.selection;
            range.start < range.end && range.start <= row.end && range.end > row.start
        })
        .map(|remote| TextSelection {
            range: row.display_range(&remote.selection),
            remote: Some(remote.color),
        });
    own.chain(others).collect()
}

/// A row's carets, each drawn over the ones before it.
fn carets(cx: Context, row: &Row, cursors: &RowCursors) -> Vec<RowCaret> {
    let width = cx.geometry.get().caret_width;
    let contains = |byte: usize| byte >= row.start && byte <= row.end;
    let typing = cx.focused.get() && cx.keyboard.get();
    let handles = cursors
        .handles
        .iter()
        .map(|(handle, byte)| (*byte, CaretKind::Handle(*handle)));
    let remote = cx.remote_cursors.get();
    let others = remote
        .iter()
        .map(|remote| (remote.caret, CaretKind::Remote(remote.color)));
    let dropped = cx.drop_caret.get().map(|byte| (byte, CaretKind::Drop));
    let own = cursors
        .carets
        .iter()
        .filter(|_| typing)
        .map(|byte| (*byte, CaretKind::Typing));
    handles
        .chain(others)
        .chain(dropped)
        .chain(own)
        .filter(|(byte, _)| contains(*byte))
        .map(|(byte, kind)| RowCaret {
            at: row.to_display(byte),
            width,
            kind,
        })
        .collect()
}

/// What an inline item is, as its piece is keyed: an item that changes this is built anew, so a
/// render hook may choose its content once (`TextMarker::kind`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum InlineKind {
    Marker(MarkerPiece),
    Quote,
    Widget,
    Run,
    Void,
}

/// A list marker's kind, without what a marker of that kind follows reactively (its number,
/// whether it is checked): a bullet edited into a task, or a bullet whose written label comes or
/// goes, gets a new piece.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum MarkerPiece {
    Bullet { written: bool },
    Number,
    Check,
}

impl InlineKind {
    fn of(item: &InlineItem) -> Self {
        match item.inline {
            Inline::Marker(ListMarker::Bullet) => Self::Marker(MarkerPiece::Bullet {
                written: !item.label.is_empty(),
            }),
            Inline::Marker(ListMarker::Number(_)) => Self::Marker(MarkerPiece::Number),
            Inline::Marker(ListMarker::Check(_)) => Self::Marker(MarkerPiece::Check),
            Inline::Quote => Self::Quote,
            Inline::Widget(_) => Self::Widget,
            Inline::Run(_) => Self::Run,
            Inline::Void => Self::Void,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum PieceKey {
    Text {
        text: String,
        font: (u32, FontFamily, bool, bool),
        tone: TextTone,
        underline: bool,
        strikethrough: bool,
        leaf: Option<SynHlStyle>,
    },
    Space(u32, u32),
    Blank(u32, (u32, FontFamily, bool, bool)),
    Inline(usize, InlineKind),
    /// What the input method opens beside.
    Anchor,
}

fn piece_keys(row: &Row) -> Vec<PieceKey> {
    row.spans
        .iter()
        .map(|span| match span.kind {
            SpanKind::Text => {
                let style = span.style;
                PieceKey::Text {
                    text: row
                        .display
                        .get(span.range.clone())
                        .unwrap_or_default()
                        .to_owned(),
                    font: (
                        style.font.size.to_bits(),
                        style.font.family,
                        style.font.bold,
                        style.font.italic,
                    ),
                    tone: style.tone,
                    underline: style.underline,
                    strikethrough: style.strikethrough,
                    leaf: span.leaf,
                }
            }
            SpanKind::Space(width) => PieceKey::Space(width.px.to_bits(), width.share.to_bits()),
            SpanKind::Blank(width) => {
                let font = span.style.font;
                PieceKey::Blank(
                    width.to_bits(),
                    (font.size.to_bits(), font.family, font.bold, font.italic),
                )
            }
            SpanKind::Inline(index) => PieceKey::Inline(
                index,
                row.inline
                    .get(index)
                    .map_or(InlineKind::Quote, InlineKind::of),
            ),
        })
        .collect()
}

/// The text of `row`, for the children of the `Text` its face draws: each run by `run`, and
/// what stands among them by `item`, or as nothing without one.
#[component]
pub fn TextRuns(
    row: TextRow,
    run: RenderFn<TextLeaf, TextChild>,
    item: Option<RenderFn<TextInline, NodeId>>,
) -> DynamicSegment<TextChild> {
    let keys = create_memo(move || {
        let mut keys = piece_keys(&row.model.get());
        keys.extend(row.anchor.with(Option::is_some).then_some(PieceKey::Anchor));
        keys
    });
    view! {
        <ForEach value={keys}>|key: PieceKey|
            <RowPiece row key run item />
        </ForEach>
    }
}

#[component]
fn RowPiece(
    row: TextRow,
    key: PieceKey,
    run: RenderFn<TextLeaf, TextChild>,
    item: Option<RenderFn<TextInline, NodeId>>,
) -> TextChild {
    let (cx, model) = (row.cx, row.model);
    let piece: TextChild = match key {
        PieceKey::Text {
            text,
            font: (size, family, bold, italic),
            tone,
            underline,
            strikethrough,
            leaf,
        } => run.call(TextLeaf {
            text,
            style: LeafStyle {
                font: FontId::new(f32::from_bits(size), family)
                    .bold(bold)
                    .italic(italic),
                tone,
                underline,
                strikethrough,
            },
            syntax: leaf,
        }),
        PieceKey::Anchor => view! {
            <TextItem at={row.anchor}>
                <Portal node={move || row.anchor.with(Option::is_some).then_some(cx.anchor)} />
            </TextItem>
        }
        .into_child(),
        PieceKey::Space(width, share) => view! {
            <Gap width={f32::from_bits(width)} share={f32::from_bits(share)} />
        }
        .into_child(),
        PieceKey::Blank(width, (size, family, bold, italic)) => {
            let font = FontId::new(f32::from_bits(size), family)
                .bold(bold)
                .italic(italic);
            view! {
                <Blank width={f32::from_bits(width)} font={Some(font)} />
            }
            .into_child()
        }
        PieceKey::Inline(index, kind) => {
            let text = inline_text(model, index);
            view! {
                <TextItem text>
                    <InlineView cx model index kind item />
                </TextItem>
            }
            .into_child()
        }
    };
    piece
}

fn inline_text(model: Memo<Rc<Row>>, item: usize) -> Memo<Option<Rc<str>>> {
    create_memo(move || {
        let row = model.get();
        row.spans
            .iter()
            .find(|span| span.kind == SpanKind::Inline(item))
            .and_then(|span| row.display.get(span.range.clone()))
            .map(Rc::from)
    })
}

#[component]
fn InlineView(
    cx: Context,
    model: Memo<Rc<Row>>,
    index: usize,
    kind: InlineKind,
    item: Option<RenderFn<TextInline, NodeId>>,
) -> NodeId {
    let shown = create_memo(move || model.get().inline.get(index).cloned());
    let Some(face) = item else {
        return view! {
            <Frame />
        };
    };
    match kind {
        InlineKind::Marker(_) | InlineKind::Void => {
            face.call(TextInline::Marker(marker(cx, model, shown)))
        }
        InlineKind::Quote => view! {
            <Frame />
        },
        InlineKind::Widget => view! {
            <WidgetItem cx item={shown} face />
        },
        InlineKind::Run => face.call(TextInline::Run {
            label: label_of(shown),
            author: create_memo(move || match shown.get().map(|item| item.inline) {
                Some(Inline::Run(author)) => author,
                _ => 0,
            }),
        }),
    }
}

fn label_of(item: Memo<Option<InlineItem>>) -> Memo<String> {
    create_memo(move || item.get().map(|item| item.label).unwrap_or_default())
}

fn style_of(cx: Context, item: Memo<Option<InlineItem>>) -> Memo<LeafStyle> {
    create_memo(move || match item.get() {
        Some(item) => item.style,
        None => LeafStyle::unseen(FontId::proportional(cx.font_size.get())),
    })
}

fn marker(cx: Context, model: Memo<Rc<Row>>, item: Memo<Option<InlineItem>>) -> TextMarker {
    let kind = create_memo(move || match item.get() {
        Some(InlineItem {
            inline: Inline::Marker(list),
            ..
        }) => MarkerKind::from(list),
        Some(item) => MarkerKind::Void(item.props),
        None => MarkerKind::Void(Default::default()),
    });
    let style = style_of(cx, item);
    let shown = create_memo(move || kind.get() == MarkerKind::Check(true));
    let checked = Binding::new(shown, move |_: bool| {
        let start = model.get_untracked().start;
        cx.state.set_checked(start, !shown.get_untracked());
    });
    TextMarker {
        state: cx.state,
        line: model.get_untracked().line,
        kind,
        label: label_of(item),
        depth: create_memo(move || model.get().look.depth),
        font: create_memo(move || style.get().font),
        document: cx.document,
        checked,
        disabled: cx.locked,
    }
}

/// A widget's face, with the area's popup for the selected one hung from it.
#[component]
fn WidgetItem(
    cx: Context,
    item: Memo<Option<InlineItem>>,
    face: RenderFn<TextInline, NodeId>,
) -> NodeId {
    let index = create_memo(move || match item.get().map(|item| item.inline) {
        Some(Inline::Widget(index)) => Some(index),
        _ => None,
    });
    let widget = create_memo(move || cx.widgets.get().get(index.get()?).cloned());
    let content = face.call(TextInline::Widget(WidgetHandle {
        label: label_of(item),
        icon: create_memo(move || widget.get().and_then(|widget| widget.icon)),
        broken: create_memo(move || widget.get().is_some_and(|widget| widget.broken)),
        style: style_of(cx, item),
    }));
    let Some(render) = cx.selected_widget else {
        return content;
    };
    let selected = create_memo(move || {
        cx.state.cursors().track();
        let widget = widget.get().filter(|widget| !widget.block())?;
        (cx.state.selection_ranges() == [widget.range]).then_some(index.get()?)
    });
    let pill = NodeRef::new();
    view! {
        <Frame @node_ref=&pill>
            <List direction=beui_view::types::Direction::Horizontal spacing=0.0>
                {content}
                <Show value={selected}>|index: ReadSignal<usize>|
                    <WidgetPopup anchor={pill} render index={index.get_untracked()} />
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn WidgetPopup(anchor: NodeRef, render: RenderFn<usize, NodeId>, index: usize) -> NodeId {
    let content = render.call(index);
    view! {
        <Overlay
            anchor={OverlayAnchor::Node(anchor)}
            placement=Placement::BELOW_START
            policy=LayerPolicy::Pass
            contains_focus=false
            open=true
        >
            {content}
        </Overlay>
    }
}

#[component]
fn BlockSlot(render: RenderFn<usize, NodeId>, index: usize, size: Vec2) -> NodeId {
    let content = render.call(index);
    view! {
        <Frame width={size.x} height={size.y}>{content}</Frame>
    }
}

fn gutter_handle(cx: Context, model: Memo<Rc<Row>>, fold: NodeRef) -> TextGutter {
    TextGutter {
        number: create_memo(move || gutter_number(model.get().line + 1)),
        font: create_memo(move || FontId::monospace(cx.font_size.get())),
        above: create_memo(move || model.get().space.0),
        height: create_memo(move || model.get().line_height),
        folded: create_memo(move || {
            cx.state.content().track();
            let start = model.get().start;
            cx.state
                .sections()
                .iter()
                .find(|section| section.line_start == start)
                .map(|section| section.collapsed || section.revealed)
        }),
        cx,
        fold,
    }
}

/// A line's number as the gutter shows it: a number longer than the gutter has room for is cut
/// to the digits that fit, its last ones, as the gutter's right-aligned column would clip it.
fn gutter_number(number: usize) -> String {
    let shown = number.to_string();
    shown[shown.len().saturating_sub(GUTTER_DIGITS)..].to_owned()
}
