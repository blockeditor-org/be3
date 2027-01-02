use crate::layer_policy::LayerPolicy;
use be_lib_stable_hash::HashMap;
use beui_view::types::Overflow;
use std::rc::Rc;

use accesskit::{Action, Node, Role};

use crate::layer_stack::Overlay;
use beui_text_editor_core::{ListMarker, SynHlStyle};
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::types::Align;
use beui_view::types::Placement;
use beui_view::types::Vec2;
use beui_view::types::{FontFamily, FontId, TextAlign, TextLayout, TextRun, Weight};

use beui_view::primitives::*;
use beui_view::reactive::*;

use super::cursors::{LineCursors, Selected};
use super::hooks::{
    CaretKind, MarkerKind, RowCaret, TextBlockHandle, TextBlockRoom, TextGutterHandle,
    TextInlineHandle, TextInvisible, TextLeafHandle, TextLineHandle, TextMarkerHandle,
    TextRowHandle, TextSelection, TextWidgetHandle,
};
use super::rows::{
    Inline, InlineItem, Lettering, PlacedRow, Row, RowInputs, RowKey, RowOptions, SpanKind,
    TableColumns, TextTone, block_in, build_row, row_key, table_columns,
};
use super::{Context, GUTTER_DIGITS, GeometryCell, Held, RowEntry};
use beui_view::types::{Align2, Extent, Sides};

#[component]
pub(super) fn AllLines(cx: Context) -> NodeId {
    let canvas = cx.state.canvas();
    let fill = create_memo(move || Some(cx.view_height.get()));
    let list = cx.list;
    let keys = cx.visible;
    let top = create_memo(move || Some(cx.padding.get().top));
    let estimate = create_memo(move || cx.row_estimate());
    let bottom = create_memo(move || match cx.prose.get() {
        Some(_) => Some(cx.padding.get().bottom),
        None => {
            let room = (cx.document.get().end_room - cx.padding.get().bottom).max(0.0);
            if !cx.scroll_past_end {
                return Some(room);
            }
            // Room for all but a line of the view below the last line, so it scrolls up to the
            // top.
            Some(room.max(cx.view_height.get() - estimate.get()))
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
    // The line at the top of the view, or the one a `scroll_to` is on its way to, is the row
    // the list keeps in place while rows around it are measured anew, so it stays at the top.
    let reveals = cx.state.reveals();
    let anchor = create_memo(move || {
        reveals.track();
        cx.state.content().track();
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
    let rows = create_signal(Vec2::ZERO);
    report_size(list.get(), rows);
    // The width is the rows' own extents, not where they are on screen: a text area moved or
    // panned while it is measured reports the same width, so a host fitting its box to it
    // settles in one pass.
    let content = create_memo(move || {
        let padding = cx.padding.get();
        let right = cx
            .extents
            .with(|extents| extents.values().copied().reduce(f32::max))?;
        let below = bottom.get().unwrap_or(0.0);
        Some(Vec2::new(
            right + padding.right,
            padding.top + rows.get().y + below,
        ))
    });
    create_effect(move || {
        if let Some(size) = content.get() {
            untrack(|| cx.on_content_size.call(size));
        }
    });
    lines
}

pub(super) fn scale_of(held: &Stored<Held>) -> f32 {
    held.with(|held| {
        held.rows
            .borrow()
            .values()
            .find_map(|entry| entry.text())
            .map_or(1.0, |text| text.scale())
    })
    .max(f32::EPSILON)
}

#[component]
pub(super) fn SingleLine(cx: Context) -> NodeId {
    let canvas = cx.state.canvas();
    let model = row_model(cx, create_memo(|| 0), false);
    let laid = create_signal(Vec2::ZERO);
    let geometry = GeometryCell::default();
    let holds_place = create_memo(move || model.row.with(|row| row.placeholder));
    let text = create_memo(move || {
        let laid = laid.get();
        let (pixels_per_point, _) = cx.metrics.get();
        // What a placeholder is laid out in is cut to the room there is, which goes by this.
        let whole = match holds_place.get() {
            true => cx.placeholder.get(),
            false => String::new(),
        };
        let whole = lay_out_text(
            &[TextRun::new(&whole, text_font(cx))],
            TextLayout::DEFAULT,
            pixels_per_point,
        )
        .map_or(Vec2::ZERO, |line| line.size());
        laid.max(whole)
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
    let text_width = create_memo(move || {
        let whole = text.get().x + cx.geometry.get().caret_width;
        let padding = cx.padding.get();
        match holds_place.get() {
            true => whole.min((cx.view_width.get() - padding.left - padding.right).max(0.0)),
            false => whole,
        }
    });
    view! {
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
                width={text_width}
                height={text_height}
            >
                <AreaText cx={cx} model={model} geometry laid />
            </CanvasItem>
        </Canvas>
    }
}

#[component]
fn AreaRow(cx: Context, line: ReadSignal<usize>) -> NodeId {
    let line = create_memo(move || line.get());
    let model = row_model(cx, line, false);
    let gutter = create_memo(move || Some(cx.gutter.get()));
    let renders = cx.block.is_some();
    let block = create_memo(move || model.row.get().block.filter(|_| renders));
    let room = create_memo(move || {
        block.get()?;
        Some(model.row.with(|row| TextBlockRoom::of(&cx, row)))
    });
    let stands = create_memo(move || block.get().is_some());
    // The text of a line a widget stands in place of keeps to where text is, in the widget's room.
    let sides = create_memo(move || {
        let (left, right) = room.get().map_or((0.0, 0.0), |room| room.text);
        Sides::new(left, 0.0, right, 0.0)
    });
    // The least a block takes, as a line of text would.
    let least = create_memo(move || Extent {
        min: Some(cx.row_estimate()),
        ..Extent::INTRINSIC
    });
    let block_ref = NodeRef::new();
    let row = NodeRef::new();
    let text = GeometryCell::default();
    let fold = NodeRef::new();
    register_row(&cx, &row, &text, &block_ref, &fold, model);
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
    let lines = view! {
        <List spacing=0.0>
            // Laid out while it is hidden, so what an input method composes in it goes on. Over a
            // block it takes no room, so nothing moves as it shows.
            <Frame
                height={move || match stands.get() {
                    true => Extent::px(0.0),
                    false => Extent::INTRINSIC,
                }}
                clip={model.hidden}
                raised={model.over}
                opacity={move || match model.hidden.get() {
                    true => 0.0,
                    false => 1.0,
                }}
            >
                <List spacing=0.0>
                    <Layers>
                        <Show value={model.over}>
                            // Has what is pressed there, over what lies beneath.
                            <Interactive>
                                {match cx.over_block {
                                    Some(face) => face.call(),
                                    None => view! {
                                        <Frame />
                                    },
                                }}
                            </Interactive>
                        </Show>
                        <Frame padding=sides>
                            <RowText
                                cx
                                model
                                text
                                wrap=true
                                on_laid={move |laid: Vec2| width.set(laid.x)}
                            />
                        </Frame>
                    </Layers>
                </List>
            </Frame>
            <Dynamic value={block} fallback=()>|index: usize| {
                let render = cx.block.expect("a block is only shown when the area renders them");
                let handle = TextBlockHandle {
                    widget: index,
                    room: create_memo(move || room.get().unwrap_or_default()),
                };
                view! {
                    <Frame @node_ref=&block_ref height=least>
                        <BlockItem cx model index content={render.call(handle)} />
                    </Frame>
                }
            }</Dynamic>
        </List>
    };
    let line = TextLineHandle::new(cx, model, room, lines);
    // How far right the row's text reaches from the area's left, in the area's own units: its
    // gutter, the line's indent (`TextLineHandle::left`) and the text's own width.
    let (left, lead) = (line.left, line.code_lead);
    create_effect(move || {
        let extent = cx.gutter.get() + left.get() + sides.get().left + lead.get() + width.get();
        untrack(|| {
            extents.update(|extents| {
                extents.insert(id, extent);
            })
        });
    });
    let wrapped = cx.line.call(line);
    let opacity = create_memo(move || {
        cx.items
            .map_or(1.0, |items| items.opacity(model.line.get()))
    });
    view! {
        <Frame @node_ref=&row opacity raised={model.over}>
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
    }
}

/// What stands in place of a line, which a screen reader is told the name of, and opens.
#[component]
fn BlockItem(cx: Context, model: RowModel, index: usize, content: NodeId) -> NodeId {
    let opens = !cx.on_widget_open.is_empty();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Figure);
        cx.widgets.with(|widgets| {
            let widget = widgets.get(index);
            node.set_label(widget.map_or("", |widget| widget.label.as_str()));
            if let Some(widget) = widget.filter(|widget| !widget.note.is_empty()) {
                node.set_description(widget.note.as_str());
            }
        });
        node.set_selected(cx.state.line_selection(model.start.get()).is_some());
        if opens {
            node.add_action(Action::Click);
        }
        node
    }));
    if !opens {
        return view! {
            <Frame>{content}</Frame>
        };
    }
    // The area takes the presses on it and has its keys.
    view! {
        <Interactive
            focusable=true
            tab_stop=false
            press_focus=false
            on_activate={move || cx.on_widget_open.call(index)}
        >
            {content}
        </Interactive>
    }
}

/// The words of a line drawn again, apart from the area's own rows: the name of a widget that stands
/// in its place.
#[component]
pub(super) fn RowCopy(cx: Context, line: Memo<usize>) -> NodeId {
    let model = row_model(cx, line, true);
    view! {
        <RowText cx model text={GeometryCell::default()} wrap=true on_laid={|_: Vec2| {}} />
    }
}

#[component]
fn AreaText(cx: Context, model: RowModel, geometry: GeometryCell, laid: Signal<Vec2>) -> NodeId {
    let row = NodeRef::new();
    register_row(
        &cx,
        &row,
        &geometry,
        &NodeRef::new(),
        &NodeRef::new(),
        model,
    );
    view! {
        <Frame @node_ref=&row>
            <RowText
                cx
                model
                text={geometry}
                wrap=false
                on_laid={move |size: Vec2| laid.set(size)}
            />
        </Frame>
    }
}

fn register_row(
    cx: &Context,
    row: &NodeRef,
    geometry: &GeometryCell,
    block: &NodeRef,
    fold: &NodeRef,
    model: RowModel,
) {
    let held = cx.held;
    let (row, geometry, block, fold) = (*row, geometry.clone(), *block, *fold);
    create_binding(move || {
        let line = model.line.get();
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

#[derive(Clone, PartialEq)]
struct RowEnv {
    metrics: (f32, u64),
    options: RowOptions,
}

/// How much text the rows held for a line that comes back hold in all, in bytes: a line typed on
/// is a row of its own for each letter, so a bound on their number would hold copies of a long one.
const ROW_CACHE_BYTES: usize = 1 << 16;
const TABLE_CACHE_LIMIT: usize = 64;

#[derive(Default)]
pub(super) struct RowCache {
    env: Option<RowEnv>,
    rows: HashMap<u64, Vec<(RowKey, Rc<Row>)>>,
    /// The bytes of the lines in `rows`, and a few for what any row takes.
    bytes: usize,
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
        self.bytes = 0;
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
        let adds = key.bytes().len() + 64;
        if self.bytes + adds > ROW_CACHE_BYTES {
            self.rows.clear();
            self.bytes = 0;
        }
        self.bytes += adds;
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

/// The row of a line: `row` as its text has it, wherever the line is. Each edit asks for the row and
/// the start of every line shown, so they are signals rather than memos: what a row shows is woken
/// by the row that changed alone. They are as of the last flush, while
/// `with_snapshot` is current at once: an effect reads them tracked, and only an event or a timer
/// untracked.
#[derive(Clone, Copy)]
pub(super) struct RowModel {
    pub row: ReadSignal<Rc<Row>>,
    pub line: Memo<usize>,
    /// Where its line starts in the document, which every edit above it moves.
    pub start: ReadSignal<usize>,
    /// The cursors on it.
    pub cursors: Memo<LineCursors>,
    /// What stands in place of the line's text (`Row::block`) hides it.
    pub hidden: Memo<bool>,
    /// The line's text shows over what stands in its place.
    pub over: Memo<bool>,
}

impl RowModel {
    pub fn placed(&self) -> PlacedRow {
        PlacedRow {
            row: self.row.get(),
            start: self.start.get(),
        }
    }
}

fn row_model(cx: Context, line: Memo<usize>, names_block: bool) -> RowModel {
    let content = cx.state.content();
    let row = create_linked_signal(move || {
        content.track();
        let line = line.get();
        let widgets = cx.widgets.get();
        let composition = cx.composition.get();
        let placeholder = cx.placeholder.get();
        let metrics = cx.metrics.get();
        let env = RowEnv {
            metrics,
            options: RowOptions {
                body_size: cx.font_size.get(),
                pixels_per_point: metrics.0,
                mask: cx.masked.get(),
                single_line: cx.single_line,
                prose: cx.prose.get(),
                geometry: cx.document.get(),
                code_padding: cx.code_padding.get(),
            },
        };
        cx.state.with_snapshot(|snapshot| {
            let range = snapshot.lines.range(line);
            let start = range.start;
            let placeholder = (snapshot.bytes.is_empty() && !placeholder.is_empty() && line == 0)
                .then_some(placeholder.as_str());
            if !snapshot.loaded || snapshot.highlight.is_none() {
                return Rc::new(Row {
                    len: range.end - start,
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
                collapsed: snapshot.collapsed(line),
            };
            let look = snapshot.highlight().line_look(start);
            let named = block_in(&widgets, start..range.end, &look).filter(|_| names_block);
            if let Some(block) = named {
                inputs.placeholder = Some(&widgets[block].label);
            }
            let held = cx.held.value();
            if let Some(table) = look.table {
                let columns =
                    held.row_cache
                        .borrow_mut()
                        .table(&env, snapshot.revision, table.start, || {
                            table_columns(&inputs, table.start)
                        });
                inputs.columns = Some(columns);
            }
            let key = row_key(&inputs, range);
            if let Some(row) = held.row_cache.borrow_mut().find(&env, &key) {
                return row;
            }
            cx.state.count_row_built();
            let row = Rc::new(build_row(&inputs, range));
            held.row_cache.borrow_mut().remember(key, Rc::clone(&row));
            row
        })
    });
    let start = create_linked_signal(move || {
        content.track();
        let line = line.get();
        cx.state
            .with_snapshot(|snapshot| snapshot.lines.start(line))
    });
    let find = cx.state.find_open();
    let cursors = create_memo(move || {
        let line = line.get();
        cx.cursors.of(&line, |cursors| cursors.on(line))
    });
    let placed = cx.state.placed();
    let hidden = create_memo(move || {
        let Some(len) = row.with(|row| row.block.map(|_| row.len)) else {
            return false;
        };
        let within = cursors.with(|cursors| cursors.within(len));
        cx.block.is_some() && !(within && placed.get() && (cx.focused.get() || find.get()))
    });
    let over = create_memo(move || {
        let stands = cx.block.is_some() && row.with(|row| row.block.is_some());
        stands && !hidden.get()
    });
    RowModel {
        row: row.read_only(),
        line,
        start: start.read_only(),
        cursors,
        hidden,
        over,
    }
}

fn text_font(cx: Context) -> FontId {
    FontId::proportional(cx.font_size.get())
        .weight(cx.prose.get().map_or(Weight::Regular, |prose| prose.weight))
}

#[component]
fn RowText(
    cx: Context,
    model: RowModel,
    text: GeometryCell,
    wrap: bool,
    on_laid: Callback<Vec2>,
) -> NodeId {
    let cursors = model.cursors;
    let shown = cx.text.call(TextRowHandle {
        font: create_memo(move || text_font(cx)),
        overflow: create_memo(move || {
            match wrap && cx.prose.get().is_none_or(|prose| prose.wrap) {
                true => Overflow::default(),
                false if !wrap && model.row.with(|row| row.placeholder) => Overflow::Ellipsis,
                false => Overflow::Visible,
            }
        }),
        align: create_memo(move || cx.prose.get().map(|prose| prose.align)),
        line_padding: create_memo(move || cx.line_padding()),
        hang: create_memo(move || model.row.get().hang),
        selections: create_memo(move || {
            let row = model.row.get();
            let selected = |selected: &Selected| TextSelection {
                range: row.display_range(&selected.range),
                remote: selected.by.color,
            };
            cursors.with(|cursors| cursors.selections.iter().map(selected).collect::<Vec<_>>())
        }),
        invisibles: create_memo(move || {
            let row = model.row.get();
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
        carets: create_memo(move || carets(cx, &model.row.get(), &cursors.get())),
        cx,
        model,
        anchor: create_memo(move || {
            let row = model.row.get();
            cx.focused.track();
            cursors.get().anchor.map(|byte| row.to_display(byte))
        }),
    });
    text.set(Some(shown));
    let measured = measure_text(shown);
    let size = create_memo(move || {
        measured.with(|text| text.as_ref().map_or(Vec2::ZERO, |text| text.size()))
    });
    create_effect(move || {
        let size = size.get();
        untrack(|| on_laid.call(size));
    });
    shown
}

/// A row's carets, each drawn over the ones before it.
fn carets(cx: Context, row: &Row, cursors: &LineCursors) -> Vec<RowCaret> {
    let width = cx.geometry.get().caret_width;
    let typing = cx.focused.get() && cx.keyboard.get();
    let own = cursors.carets.iter().filter(|_| typing);
    let own = own.map(|byte| (*byte, CaretKind::Typing));
    let others = cursors.others.iter().copied();
    others
        .chain(own)
        .filter(|(byte, _)| *byte <= row.len)
        .map(|(byte, kind)| RowCaret {
            at: row.to_display(byte),
            width,
            kind,
        })
        .collect()
}

/// What an inline item is, as its piece is keyed: an item that changes this is built anew, so a
/// render hook may choose its content once (`TextMarkerHandle::kind`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum InlineKind {
    Marker(MarkerPiece),
    Quote,
    Widget,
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
            Inline::Void => Self::Void,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum PieceKey {
    Text {
        text: String,
        font: (u32, FontFamily, Weight, bool),
        tone: TextTone,
        underline: bool,
        strikethrough: bool,
        leaf: Option<SynHlStyle>,
    },
    Space(u32, u32),
    Blank(u32, (u32, FontFamily, Weight, bool)),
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
                        style.font.weight,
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
                    (font.size.to_bits(), font.family, font.weight, font.italic),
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
    row: TextRowHandle,
    run: RenderFn<TextLeafHandle, TextChild>,
    item: Option<RenderFn<TextInlineHandle, NodeId>>,
) -> DynamicSegment<TextChild> {
    let keys = create_memo(move || {
        let mut keys = piece_keys(&row.model.row.get());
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
    row: TextRowHandle,
    key: PieceKey,
    run: RenderFn<TextLeafHandle, TextChild>,
    item: Option<RenderFn<TextInlineHandle, NodeId>>,
) -> TextChild {
    let (cx, model) = (row.cx, row.model);
    let piece: TextChild = match key {
        PieceKey::Text {
            text,
            font: (size, family, weight, italic),
            tone,
            underline,
            strikethrough,
            leaf,
        } => run.call(TextLeafHandle {
            text,
            style: Lettering {
                font: FontId::new(f32::from_bits(size), family)
                    .weight(weight)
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
        PieceKey::Blank(width, (size, family, weight, italic)) => {
            let font = FontId::new(f32::from_bits(size), family)
                .weight(weight)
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

fn inline_text(model: RowModel, item: usize) -> Memo<Option<Rc<str>>> {
    create_memo(move || {
        let row = model.row.get();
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
    model: RowModel,
    index: usize,
    kind: InlineKind,
    item: Option<RenderFn<TextInlineHandle, NodeId>>,
) -> NodeId {
    let shown = create_memo(move || model.row.get().inline.get(index).cloned());
    let Some(face) = item else {
        return view! {
            <Frame />
        };
    };
    match kind {
        InlineKind::Marker(_) | InlineKind::Void => {
            face.call(TextInlineHandle::Marker(marker(cx, model, shown)))
        }
        InlineKind::Quote => view! {
            <Frame />
        },
        InlineKind::Widget => view! {
            <WidgetItem cx item={shown} face />
        },
    }
}

fn label_of(item: Memo<Option<InlineItem>>) -> Memo<String> {
    create_memo(move || item.get().map(|item| item.label).unwrap_or_default())
}

fn style_of(cx: Context, item: Memo<Option<InlineItem>>) -> Memo<Lettering> {
    create_memo(move || match item.get() {
        Some(item) => item.style,
        None => Lettering::unseen(FontId::proportional(cx.font_size.get())),
    })
}

fn marker(cx: Context, model: RowModel, item: Memo<Option<InlineItem>>) -> TextMarkerHandle {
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
        let start = untrack(|| model.start.get());
        cx.state.set_checked(start, !shown.get_untracked());
    });
    TextMarkerHandle {
        cx,
        state: cx.state,
        line: model.line.get_untracked(),
        kind,
        label: label_of(item),
        depth: create_memo(move || model.row.get().look.depth),
        font: create_memo(move || style.get().font),
        document: cx.document,
        spaced: create_memo(move || {
            let row = model.row.get();
            !row.display[..row.hang].ends_with(['-', '*', '+', '.', ')'])
        }),
        checked,
        disabled: cx.locked,
    }
}

/// A widget's face, with the area's popup for the selected one hung from it.
#[component]
fn WidgetItem(
    cx: Context,
    item: Memo<Option<InlineItem>>,
    face: RenderFn<TextInlineHandle, NodeId>,
) -> NodeId {
    let index = create_memo(move || match item.get().map(|item| item.inline) {
        Some(Inline::Widget(index)) => Some(index),
        _ => None,
    });
    let widget = create_memo(move || cx.widgets.get().get(index.get()?).cloned());
    let content = face.call(TextInlineHandle::Widget(TextWidgetHandle {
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
        let widget = widget.get().filter(|widget| !widget.block)?;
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

fn gutter_handle(cx: Context, model: RowModel, fold: NodeRef) -> TextGutterHandle {
    TextGutterHandle {
        number: create_memo(move || gutter_number(model.line.get() + 1)),
        font: create_memo(move || FontId::monospace(cx.font_size.get())),
        above: create_memo(move || model.row.get().space.0),
        height: create_memo(move || model.row.get().line_height),
        folded: create_memo(move || {
            cx.folding.track();
            cx.state.fold_of(model.line.get())
        }),
        fold,
    }
}

/// A line's number as the gutter shows it: a number longer than the gutter has room for is cut
/// to the digits that fit, its last ones, as the gutter's right-aligned column would clip it.
fn gutter_number(number: usize) -> String {
    let shown = number.to_string();
    shown[shown.len().saturating_sub(GUTTER_DIGITS)..].to_owned()
}
