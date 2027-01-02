use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use be_sdk_beui::be_block_content::be_block_model::{ObjectId, RichText, Sequence};
use be_sdk_beui::beui::TextScale;
use be_sdk_beui::beui::native::rich::{RichLayout, RichRun};
use be_sdk_beui::beui::native::{core_painter, with_document};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    CanvasView, Color, Color32, Key, KeyAt, KeyPhase, NodeId, Pos2, Rect, TextAlign, Vec2,
    native::line_height, pos2, reactive::Painter,
};
use be_sdk_text::live_text::{FieldOf, LiveText, Synced};
use be_sdk_text::{SharedCaret, remote_carets};
use be_type_infinite_canvas::{
    Canvas, CanvasEntity, CanvasPoint, CanvasShape, CanvasTextAlign, CanvasTextStyle,
    CanvasTextVerticalAlign, CanvasTextWeight, Entity,
};
use beui_text_editor_core::schema::basic::{
    BOLD, Basic, HEADING, ITALIC, STRIKETHROUGH, UNDERLINE,
};
use beui_text_editor_core::{EditorCommand, TextBuffer};
use uuid::Uuid;

use crate::geometry::{TEXT_INSET, line_of};

use super::paint::{cut_off, path_middle, resolve_color, with_opacity};
use super::state::{CanvasState, TextEntry};
use beui::Sides;

pub(crate) fn font_px(entity: &CanvasEntity, scale: f32) -> f32 {
    (entity.style.text_size.px() * scale).clamp(4.0, 256.0)
}

pub(crate) fn weight(weight: CanvasTextWeight) -> Weight {
    match weight {
        CanvasTextWeight::Regular => Weight::Regular,
        CanvasTextWeight::Bold => Weight::Bold,
    }
}

pub(crate) fn prose(text_style: CanvasTextStyle, font_px: f32) -> Prose {
    let gap = line_height(font_px) * (text_style.line_height.max(0.5) - 1.0) / 2.0;
    Prose {
        weight: weight(text_style.weight),
        align: match text_style.alignment {
            CanvasTextAlign::Left => TextAlign::Start,
            CanvasTextAlign::Center => TextAlign::Center,
            CanvasTextAlign::Right => TextAlign::End,
        },
        vertical_align: match text_style.vertical_alignment {
            CanvasTextVerticalAlign::Top => TextAlign::Start,
            CanvasTextVerticalAlign::Middle => TextAlign::Center,
            CanvasTextVerticalAlign::Bottom => TextAlign::End,
        },
        line_padding: (gap, gap),
        wrap: text_style.wrap,
    }
}

pub(crate) fn labels(shape: CanvasShape) -> bool {
    matches!(
        shape,
        CanvasShape::Rectangle | CanvasShape::Ellipse | CanvasShape::Diamond | CanvasShape::Path
    )
}

pub(crate) fn writes(entity: &CanvasEntity) -> bool {
    !entity.is_hidden() && (entity.shape == CanvasShape::Text || labels(entity.shape))
}

pub(crate) fn text_style(entity: &CanvasEntity) -> CanvasTextStyle {
    match entity.shape {
        CanvasShape::Text => entity.text_style,
        CanvasShape::Path => CanvasTextStyle {
            alignment: CanvasTextAlign::Center,
            vertical_alignment: CanvasTextVerticalAlign::Middle,
            wrap: false,
            ..entity.text_style
        },
        _ => CanvasTextStyle {
            alignment: CanvasTextAlign::Center,
            vertical_alignment: CanvasTextVerticalAlign::Middle,
            wrap: true,
            ..entity.text_style
        },
    }
}

/// Whether an entity's text has nothing that only a text area draws, such as a list, a quote, code
/// or a link.
pub(crate) fn is_plain(entity: &CanvasEntity) -> bool {
    const PAINTED: [&str; 5] = [BOLD, ITALIC, UNDERLINE, STRIKETHROUGH, HEADING];
    let mut seeds = entity.text.seeds().iter();
    seeds.all(|seed| PAINTED.contains(&seed.key.as_str()))
}

pub(crate) const MISSING: Color32 = Color32::from_rgb(255, 105, 180);

/// A line of an entity's text, painted without a text area.
pub(crate) struct Written {
    pub(crate) origin: Vec2,
    pub(crate) layout: Rc<RichLayout>,
    /// Where it has what only a text area draws.
    pub(crate) missing: Vec<Rect>,
}

impl Written {
    fn rect(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO + self.origin, self.layout.size)
    }

    /// The colour of `run`, a part of it, where the text is written in `ink`.
    pub(crate) fn ink_of(run: &RichRun, ink: Color32) -> Color32 {
        match run.style.color == Color::TRANSPARENT {
            true => Color32::TRANSPARENT,
            false => ink,
        }
    }
}

/// An entity's text laid out, kept while it is as it was: a move, a turn or another colour leaves
/// its lines alone.
#[derive(Default)]
pub(crate) struct WrittenText {
    laid: RefCell<Option<Laid>>,
}

struct Laid {
    text: RichText,
    by: LaidBy,
    /// How far down it is laid out, if that is not all of it.
    down_to: Option<f32>,
    lines: Rc<[LaidLine]>,
}

/// What the lines of a text depend on, beside its words.
#[derive(Clone, Copy, PartialEq)]
struct LaidBy {
    style: CanvasTextStyle,
    px: f32,
    width: f32,
    scale: f32,
    fonts: u64,
}

struct LaidLine {
    layout: Rc<RichLayout>,
    height: f32,
    indent: f32,
}

impl WrittenText {
    /// The lines of `entity`'s text that show, and what to clip them to, if any reaches out of its box.
    pub(crate) fn lines(
        &self,
        painter: &Painter,
        entity: &CanvasEntity,
        camera: CanvasView,
    ) -> (Vec<Written>, Option<Rect>) {
        if entity.text.is_empty() || !writes(entity) {
            return Default::default();
        }
        let region = text_region(entity);
        let shown = Rect::from_min_max(camera.to_screen(region.min), camera.to_screen(region.max));
        let inner = shown.shrink(TEXT_INSET * camera.scale);
        let style = text_style(entity);
        // Of its size alone, as what its corners are apart changes a little with where it is.
        let size = text_size(entity);
        let ctx = core_painter(painter).ctx();
        let by = LaidBy {
            style,
            px: font_px(entity, 1.0) * camera.scale,
            width: (size.x - 2.0 * TEXT_INSET) * camera.scale,
            scale: ctx.pixels_per_point(),
            fonts: ctx.fonts_generation(),
        };
        let laid = self.laid_out(painter, &entity.text, by, size.y * camera.scale);
        // Where a text area has them: on whole pixels, from the top once they have no room.
        let grid = core_painter(painter).pixel_grid();
        let room = inner.height() - laid.iter().map(|line| line.height).sum::<f32>();
        let room = room.max(0.0);
        let mut top = match style.vertical_alignment {
            CanvasTextVerticalAlign::Top => inner.top(),
            CanvasTextVerticalAlign::Middle => inner.top() + grid.snap(room / 2.0),
            CanvasTextVerticalAlign::Bottom => inner.top() + room,
        };
        let mut lines = Vec::with_capacity(laid.len());
        for line in laid.iter() {
            let origin = grid
                .snap_pos(pos2(inner.left() + line.indent, top))
                .to_vec2();
            top += line.height;
            let mut missing: Vec<Rect> = line
                .layout
                .inline_rects()
                .into_iter()
                .map(|(_, rect)| rect.translate(origin))
                .collect();
            if line.indent > 0.0 {
                missing.push(Rect::from_min_size(
                    pos2(origin.x - line.indent, origin.y),
                    Vec2::new(line.indent, line.layout.size.y),
                ));
            }
            let layout = Rc::clone(&line.layout);
            let line = Written {
                origin,
                layout,
                missing,
            };
            let mut parts = line.missing.iter().copied().chain([line.rect()]);
            if parts.any(|part| part.intersect(shown).is_positive()) {
                lines.push(line);
            }
        }
        let fits = |line: &Written| {
            let line = line.rect();
            shown.contains(line.min) && shown.contains(line.max)
        };
        // A clip keeps shapes from being drawn together, so only what reaches out has one.
        let clip = (!lines.iter().all(fits)).then_some(shown);
        (lines, clip)
    }

    /// The lines of `text`, less those further down than `reach`.
    fn laid_out(
        &self,
        painter: &Painter,
        text: &RichText,
        by: LaidBy,
        reach: f32,
    ) -> Rc<[LaidLine]> {
        let mut held = self.laid.borrow_mut();
        if let Some(laid) = held.as_ref()
            && laid.by == by
            && laid.text == *text
            && laid.down_to.is_none_or(|down_to| reach <= down_to)
        {
            return Rc::clone(&laid.lines);
        }
        let prose = prose(by.style, by.px);
        let square = line_height(by.px);
        let painter = core_painter(painter);
        let grid = painter.pixel_grid();
        let (mut down, mut whole) = (0.0, true);
        let lines = lay_out_prose(
            Arc::new(TextBuffer::rich(text.bytes(), text.seeds())),
            Arc::new(Basic),
            by.px,
            prose,
            by.width,
            Color32::WHITE.into(),
            document_geometry(TextScale::default()),
            by.scale,
            square,
            |pieces, options| {
                if down >= reach {
                    whole = false;
                    return None;
                }
                let mut layout = painter.rich_layout(pieces, options);
                let shown = layout.lines.partition_point(|line| down + line.top < reach);
                whole &= shown == layout.lines.len();
                layout.lines.truncate(shown);
                down += grid.snap_up(layout.size.y);
                Some(layout)
            },
        );
        let lines: Rc<[LaidLine]> = lines
            .into_iter()
            .map(|ProseLine { mut layout, quote }| {
                let height = grid.snap_up(layout.size.y);
                let indent = quote as f32 * square;
                layout.align(by.width - indent, prose.align, |x| grid.snap(x));
                LaidLine {
                    layout: Rc::new(layout),
                    height,
                    indent,
                }
            })
            .collect();
        *held = Some(Laid {
            text: text.clone(),
            by,
            down_to: (!whole).then_some(reach),
            lines: Rc::clone(&lines),
        });
        lines
    }

    pub(crate) fn paint(
        &self,
        painter: &Painter,
        entity: &CanvasEntity,
        ink: Color32,
        camera: CanvasView,
    ) {
        let (lines, clip) = self.lines(painter, entity, camera);
        let painter = &cut_off(painter, clip);
        for Written {
            origin,
            layout,
            missing,
        } in lines
        {
            for rect in missing {
                painter.rect_filled(rect, 0.0, MISSING);
            }
            core_painter(painter).rich_runs(&layout, origin, |run| {
                (
                    Written::ink_of(run, ink),
                    run.style.underline,
                    run.style.strikethrough,
                )
            });
        }
    }
}

pub(crate) fn text_turn(entity: &CanvasEntity) -> f32 {
    match entity.shape {
        CanvasShape::Path => 0.0,
        _ => entity.transform().rotation,
    }
}

/// The size of the box an entity's text is written in.
fn text_size(entity: &CanvasEntity) -> CanvasPoint {
    if entity.shape != CanvasShape::Path {
        return entity.transform().size;
    }
    let px = entity.style.text_size.px();
    let text = entity.text.to_str_lossy();
    let lines = text.lines().count().max(1) as f32;
    let widest = text.lines().map(|line| line.chars().count()).max();
    let widest = widest.unwrap_or(0) as f32;
    CanvasPoint::new(
        (widest * px * 0.35 + px) * 2.0,
        (lines * px * 0.75 + px) * 2.0,
    )
}

/// The box an entity's text is written in: about its middle, or about that of a line.
pub(crate) fn text_region(entity: &CanvasEntity) -> Rect {
    let center = match entity.shape {
        CanvasShape::Path => path_middle(&line_of(entity)),
        _ => entity.transform().center,
    };
    let size = text_size(entity);
    Rect::from_center_size(pos2(center.x, center.y), Vec2::new(size.x, size.y))
}

#[derive(Clone, PartialEq)]
struct Shown {
    placeholder: String,
    text_style: CanvasTextStyle,
    size: f32,
    color: Color32,
    locked: bool,
    region: Rect,
    turn: f32,
}

#[component]
pub(crate) fn EntityText(
    state: CanvasState,
    id: Uuid,
    entity: Memo<Option<CanvasEntity>>,
    outer: Memo<Rect>,
    editing: Memo<bool>,
) -> NodeId {
    provide_text_scale(create_signal(TextScale::default()).read_only());
    let theme = use_theme();
    let shown = create_memo(move || {
        let entity = entity.get().filter(writes)?;
        Some(Shown {
            size: font_px(&entity, 1.0),
            placeholder: entity.placeholder.clone(),
            text_style: text_style(&entity),
            color: with_opacity(
                resolve_color(
                    entity.style.stroke_color,
                    beui::reactive::resolve_color(theme.text.get()),
                ),
                entity.style.opacity,
            ),
            locked: entity.is_locked(),
            region: text_region(&entity),
            turn: text_turn(&entity),
        })
    });
    let placeholder = create_memo(move || {
        shown
            .get()
            .map(|shown| shown.placeholder)
            .unwrap_or_default()
    });
    let color = create_memo(move || {
        TextColor::Custom(
            (shown
                .get()
                .map_or(Color32::TRANSPARENT, |shown| shown.color))
            .into(),
        )
    });
    let font_size = create_memo(move || shown.get().map_or(20.0, |shown| shown.size));
    let size = create_memo(move || TextSize::Custom(font_size.get()));
    let prose = create_memo(move || {
        let text_style = shown
            .get()
            .map(|shown| shown.text_style)
            .unwrap_or_default();
        Some(prose(text_style, font_size.get()))
    });
    let disabled =
        create_memo(move || !editing.get() || shown.get().is_none_or(|shown| shown.locked));
    let turn = create_memo(move || match editing.get() {
        true => 0.0,
        false => shown.get().map_or(0.0, |shown| shown.turn),
    });
    let turned = create_memo(move || turn.get() != 0.0);
    let padding = create_memo(move || {
        let (outer, inner) = (
            outer.get(),
            shown.get().map_or(Rect::ZERO, |shown| shown.region),
        );
        Padding::custom(Sides::new(
            (inner.left() - outer.left()).max(0.0),
            (inner.top() - outer.top()).max(0.0),
            (outer.right() - inner.right()).max(0.0),
            (outer.bottom() - inner.bottom()).max(0.0),
        ))
    });
    let field = NodeRef::new();
    let grows = create_signal(false);
    let area = live_text(state, id, editing, grows);
    // Before it takes the keyboard from the one that was typed into, if any.
    if editing.get_untracked()
        && let Some((anchor, focus)) = state.type_into(field)
    {
        let end = area.bytes().len();
        area.select(anchor.min(end)..focus.min(end));
    }
    let content = create_signal(Vec2::ZERO);
    create_effect(move || {
        if !editing.get() {
            grows.set(false);
        }
    });
    create_effect(move || {
        let content = content.get();
        if !editing.get() || !grows.get() || content == Vec2::ZERO {
            return;
        }
        untrack(|| {
            if state.fit_edited_text(id, content)
                && let Some(node) = field.try_get()
            {
                node.keep_in_view();
            }
        });
    });
    let remote_cursors = peer_carets(state, id, area);
    share_caret(state, id, field, area, editing);
    create_effect(move || {
        // Its rows are there to be pressed once it has a size.
        let laid_out = content.get() != Vec2::ZERO;
        if !editing.get() {
            return;
        }
        untrack(|| {
            state.type_into(field);
            if laid_out && let Some(entry) = state.take_text_entry() {
                with_document(|document| {
                    document.report_after_layout(move || enter(area, field, entry))
                });
            }
        });
    });
    on_key(
        KeyAt::Node(field),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if !escaped || !editing.get_untracked() {
                return false;
            }
            state.finish_text();
            state.focus_surface();
            true
        },
    );
    let left = move |has_focus: bool| {
        if !has_focus && editing.get_untracked() && state.typed_into() == Some(field) {
            state.finish_text();
        }
    };
    view! {
        <Frame padding={padding}>
            <Frame rotate={turn}>
                // A text area cuts what it has no room for off at an upright box.
                <Frame clip={turned}>
                    <TextArea
                        @node_ref=&field
                        @test_id={format!("infinite-canvas.text.{id}")}
                        state={area}
                        line_numbers=false
                        find=false
                        color
                        size
                        padding=TEXT_PADDING
                        placeholder
                        disabled
                        focused={editing}
                        prose
                        remote_cursors
                        on_content_size={move |size: Vec2| content.set(size)}
                        on_focus_change={left}
                    />
                </Frame>
            </Frame>
        </Frame>
    }
}

const TEXT_PADDING: Padding = Padding::all(Space::Custom(TEXT_INSET));

fn peer_carets(state: CanvasState, id: Uuid, area: TextAreaState) -> Memo<Vec<RemoteTextCursor>> {
    let carets = state.peer_carets();
    let theirs = create_memo(move || {
        carets.with(|carets| {
            carets
                .iter()
                .filter(|(caret, _)| caret.entity == id)
                .map(|(caret, color)| (caret.caret, *color))
                .collect::<Vec<_>>()
        })
    });
    create_memo(move || {
        let theirs = theirs.get();
        if theirs.is_empty() {
            return Vec::new();
        }
        area.content().track();
        remote_carets(area, theirs)
    })
}

fn share_caret(
    state: CanvasState,
    id: Uuid,
    field: NodeRef,
    area: TextAreaState,
    editing: Memo<bool>,
) {
    create_effect(move || {
        let caret = match editing.get() {
            true => {
                area.cursors().track();
                area.content().track();
                untrack(|| {
                    state.note_selected(field, selected_in(area));
                    SharedCaret::of(area)
                })
            }
            false => None,
        };
        untrack(|| state.note_caret(id, caret));
    });
    on_cleanup(move || {
        // Another field may have taken its place, whose caret it is then.
        if state.is_alive() && state.typed_into().is_none_or(|typed| typed == field) {
            state.note_caret(id, None);
        }
    });
}

/// From where up to its caret is selected in `area`.
fn selected_in(area: TextAreaState) -> Option<(usize, usize)> {
    area.with_core(|core| {
        let selected = core.cursor_positions().first()?.pos;
        let index = |at| core.position_index(at);
        Some((index(selected.anchor)?, index(selected.focus)?))
    })
}

fn live_text(
    state: CanvasState,
    id: Uuid,
    editing: Memo<bool>,
    grows: Signal<bool>,
) -> TextAreaState {
    let object = ObjectId::from_uuid(id);
    let content = state.content();
    let document = Arc::new(LiveText::new(FieldOf::<Canvas>::rich(object, Entity::TEXT)));
    let _ = untrack(|| content.read(|content| document.adopt(content)));
    document.take_external_edit();
    let area = TextAreaState::with_schema(
        Arc::clone(&document) as Arc<dyn beui_text_editor_core::Document>,
        Arc::new(Basic),
    );
    let stored = content.field(object, Entity::TEXT);
    let adopted = StoredCell::new(false);
    let fitted = StoredCell::new(0_u64);
    create_effect(move || {
        area.content().track();
        let editing = editing.get();
        match editing {
            true => {
                content.track();
            }
            false => stored.track(),
        }
        untrack(|| {
            if !adopted.is_alive() {
                return;
            }
            if !editing {
                if adopted.replace(false) {
                    document.sync(&content.live(), false);
                }
                let _ = content.read(|content| document.adopt(content));
                if document.take_external_edit() {
                    area.sync();
                }
                return;
            }
            let first = !adopted.get();
            // A new text box is written with what is first typed, composed or pasted into it.
            if state.drafts(id) && !document.with_text(Sequence::is_empty) {
                state.write_draft(id);
            }
            match document.sync(&content.live(), first) {
                Synced::Waiting => return,
                Synced::External | Synced::Unchanged => area.sync(),
            }
            adopted.set(true);
            let revision = beui_text_editor_core::Document::revision(document.as_ref());
            let changed = match first {
                true => {
                    fitted.set(revision);
                    area.bytes().is_empty()
                }
                false => fitted.replace(revision) != revision,
            };
            if changed && !grows.get_untracked() {
                grows.set(true);
            }
        });
    });
    area
}

fn enter(area: TextAreaState, field: NodeRef, entry: TextEntry) {
    let Some(node) = field.try_get() else {
        return;
    };
    let range = match entry {
        TextEntry::All => {
            area.execute(EditorCommand::SelectAll);
            return;
        }
        TextEntry::At(at) => {
            let text = with_document(|document| {
                let surface = document.api::<TextAreaSurfaceApi>(node).surface();
                document.api::<TextAreaApi>(surface)
            });
            let at = text.index_at(at);
            at..at
        }
    };
    area.select(range);
}
