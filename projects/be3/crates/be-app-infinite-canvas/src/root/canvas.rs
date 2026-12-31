use be_sdk_beui::beui::CanvasView;
use be_sdk_beui::beui::canvas::{Bleed, Canvas, CanvasItem, Drawing, Interactive};
use be_sdk_beui::beui::{FingerClaim, PointerId};
use std::rc::Rc;

use be_type_infinite_canvas::{CanvasEntity, CanvasShape};
use std::cell::RefCell;
use std::collections::HashSet;

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    KeyPress, NodeId, PointerPress, Pos2, Rect, Vec2,
    accesskit::{Node, Role},
    pos2,
    reactive::Painter,
};
use be_sdk_beui::{ChildBlock, ChildMode, ChildState, ChildTarget, EditorExt, LiveExt};
use uuid::Uuid;

use crate::geometry::*;

use super::arrival::ArrivingCard;
use super::entities::{Embedding, LEAST_EMBEDDED, Piece, embedded_side, stepped};
use super::grid::{GridLook, GridTile, GridTileItem, zoom_step};
use super::menu::CanvasMenu;
use super::overlay::{Badge, FrameName, Hint, Live, Overlay, PathGrips};
use super::paint::{EntityPaint, Palette, drawn_bounds, frame_fill};
use super::raster::{RasterGuideDrawing, raster_image, rastering};
use super::sketch::{Sketch, SketchKey};
use super::stand_in::StandIns;
use super::state::{CanvasState, Gesture, Tool};
use super::text::{EntityText, is_plain, text_region, writes};
use crate::freehand::{self, LiveStroke};
use crate::raster::PixelTool;
use beui::clipboard::formats;
use beui::{ClipItem, Color32, Sides};

const ITEM_MARGIN: f32 = 2.0;

#[component]
pub(crate) fn CanvasStage(state: CanvasState) -> NodeId {
    // The stage, and where its canvas is laid out: beyond the stage, beneath what covers its edges.
    let clear = create_signal(Rect::ZERO);
    let placed = create_signal(Rect::ZERO);
    let parent = state.editor().placed_content().signal();
    let shown = create_memo(move || match parent.get() {
        Some(parent) => parent.intersect(placed.get()),
        None => placed.get(),
    });
    let clear_shown = create_memo(move || clear.get().intersect(shown.get()));
    create_effect(move || state.set_stage(clear_shown.get(), shown.get()));

    // The camera is in the canvas's own points, and the canvas is laid out at `shown`.
    let canvas = NodeRef::new();
    state.editor().name_canvas(&canvas);
    let seen = create_memo(move || Rect::from_min_size(Pos2::ZERO, shown.get().size()));
    let view = state.editor().canvas().signal();
    let world = state.editor().world().signal();
    let within = move |rect: Rect| rect.translate(-shown.get().min.to_vec2());
    let clear_seen = create_memo(move || within(clear_shown.get()));
    let camera = create_memo(move || {
        super::state::camera_view(view.get(), world.get(), within(clear.get()), state.framed())
    });
    let viewed = create_memo(move || {
        let camera = camera.get().filter(|_| seen.get().is_positive())?;
        Some(WorldRect::of(camera.rect_to_canvas(seen.get())))
    });
    // A signal, not a memo: a pan has whatever reads a memo of the camera checked again, and a node of
    // every frame and embed reads this.
    let zoom = create_signal(None::<f32>);
    create_effect(move || zoom.set(camera.get().map(|camera| camera.scale)));
    let scale = create_memo(move || zoom.get().unwrap_or(1.0));
    // None at full size and closer.
    let least = create_memo(move || match scale.get() {
        scale if scale >= 1.0 => 0.0,
        scale => stepped(LEAST_BUILT, scale),
    });
    create_effect(move || {
        let (view, least) = (viewed.get(), least.get());
        state.entities.show(view, least);
    });
    let pinned = create_memo(move || {
        [state.editing_text.get(), state.focused_editor.get()]
            .into_iter()
            .flatten()
            .chain(state.strokes().get())
            .collect::<Vec<_>>()
    });
    let pieces = state
        .entities
        .shown(pinned, viewed, least, state.previewing());
    let near_ids = create_memo(move || {
        let mut built = HashSet::<Uuid>::new();
        pieces.with(|pieces| Piece::built(pieces, &mut built));
        built
    });
    let embedding = create_memo(move |previous: Option<&Vec<Uuid>>| {
        let scale = scale.get();
        let held: HashSet<Uuid> = previous.into_iter().flatten().copied().collect();
        let focused = state.focused_editor.get();
        let large = |entity: &Embedding| {
            let least = match held.contains(&entity.id) {
                true => LEAST_EMBEDDED * HELD,
                false => LEAST_EMBEDDED,
            };
            entity.side * scale >= least || focused == Some(entity.id)
        };
        near_ids.with(|near| {
            state.entities.embedding().with(|embedding| {
                let near = embedding.iter().filter(|entity| near.contains(&entity.id));
                let few = near.clone().count() <= FEW_EMBEDDED;
                let shown =
                    near.filter(|entity| large(entity) || (few && held.contains(&entity.id)));
                shown.map(|entity| entity.id).collect::<Vec<_>>()
            })
        })
    });
    let inset = create_memo(move || {
        let (placed, shown) = (placed.get(), shown.get());
        Padding::custom(Sides::new(
            (shown.left() - placed.left()).max(0.0),
            (shown.top() - placed.top()).max(0.0),
            (placed.right() - shown.right()).max(0.0),
            (placed.bottom() - shown.bottom()).max(0.0),
        ))
    });
    let previewing = state.previewing();
    let framed = create_memo(move || {
        let frames = state.entities.frames();
        frames.with(|frames| frames.iter().any(|frame| !frame.is_hidden()))
    });
    let chrome = Chrome::new(state, zoom);
    // With frames, their own dots alone.
    let tiles = create_memo(move || match (chrome.grid.get(), camera.get()) {
        (Some(look), Some(camera)) if !framed.get() => {
            look.tiles(camera.rect_to_canvas(seen.get()))
        }
        _ => Vec::new(),
    });
    let named = create_memo(move || {
        let window = state.entities.window().get().filter(|_| !previewing);
        state.entities.frames().with(|frames| {
            let shown = frames.iter().filter(|frame| {
                !frame.is_hidden()
                    && window.is_some_and(|window| window.touches(drawn_bounds(frame)))
            });
            shown.map(|frame| frame.id).collect::<Vec<_>>()
        })
    });
    // As high on screen at any zoom, and none before the camera has a scale.
    let name_height = create_memo(move || {
        zoom.get()
            .map_or(0.0, |scale| state.frame_label.get().px() / scale)
    });
    let outside_frames = create_memo(move || match !previewing && framed.get() {
        true => ColorRole::Dim,
        false => ColorRole::None,
    });
    let reaching = NodeRef::new();
    let built = view! {
        <Frame>
            <Bleed @node_ref=&reaching>
                <CanvasMenu disabled={previewing}>
                    <Frame padding={inset} fill={outside_frames}>
                        <CanvasSurface state={state}>
                            <Canvas
                                @node_ref=&canvas
                                view={camera}
                                on_reveal={reveal_by(state.editor())}
                                @test_id={"infinite-canvas.canvas"}
                            >
                                <ForEach value={tiles}>|tile: GridTile|
                                    <GridTileItem tile look={chrome.grid} within={None} />
                                </ForEach>
                                <ForEach
                                    value={pieces}
                                    key={|piece: &Piece| piece.key()}
                                >|piece: ReadSignal<Piece>|
                                    <PieceItem state piece chrome />
                                </ForEach>
                                <ForEach value={named}>|id: Uuid|
                                    <FrameNameItem state id height={name_height} />
                                </ForEach>
                                <ForEach value={embedding}>|id: Uuid|
                                    <EntityEmbed state id scale />
                                </ForEach>
                                {(!previewing).then(|| view! {
                                    <CanvasHint state={state} camera={camera} stage={clear_seen} />
                                    <ArrivingCard state={state} />
                                    <CanvasOverlay state={state} camera={camera} />
                                    <LiveOverlay state={state} camera={camera} stage={seen} />
                                })}
                            </Canvas>
                        </CanvasSurface>
                    </Frame>
                </CanvasMenu>
            </Bleed>
        </Frame>
    };
    create_effect(move || {
        if let Some(shown) = follow_window_rect(built) {
            clear.set(shown);
        }
    });
    create_effect(move || {
        if let Some(shown) = follow_window_rect(reaching.get()) {
            placed.set(shown);
        }
    });
    built
}

/// Of how many blocks in view those shown by their apps already stay so however small: an app let go
/// of starts again when it is zoomed in on.
const FEW_EMBEDDED: usize = 32;

/// How much smaller than it begins at a block shown by its app stays so among more than those:
/// starting an app is what costs, so a zoom wavering there does not let go of it and start it again.
const HELD: f32 = 0.75;

/// The size on screen under which an entity is drawn as its stand-in.
const LEAST_BUILT: f32 = 8.0;

const REVEAL_STEP: f32 = 0.35;

fn reveal_by(editor: be_sdk_beui::Editor) -> Callback<Vec2> {
    Callback::new(move |delta: Vec2| {
        let step = match motion().animates() && (delta * REVEAL_STEP).length() >= 1.0 {
            true => delta * REVEAL_STEP,
            false => delta,
        };
        editor.pan(step);
    })
}

/// What the canvas and its frames draw that is no part of a picture of them.
#[derive(Clone, Copy)]
struct Chrome {
    grid: Memo<Option<GridLook>>,
    /// About a point on screen, None in a preview.
    hairline: Memo<Option<f32>>,
}

impl Chrome {
    fn new(state: CanvasState, zoom: Signal<Option<f32>>) -> Self {
        let grid = state.grid();
        let live = !state.previewing();
        let theme = use_theme();
        let scale = move || zoom.get().filter(|_| live);
        Self {
            grid: create_memo(move || {
                let color = beui::reactive::resolve_color(theme.border.get());
                GridLook::new(grid.get().shown()?, scale()?, color)
            }),
            hairline: create_memo(move || Some(1.0 / zoom_step(scale()?))),
        }
    }
}

#[component]
fn CanvasSurface(state: CanvasState, children: Option<Child>) -> NodeId {
    let cursor = create_memo(move || state.cursor());
    let interactive = !state.previewing();
    let surface = state.surface();
    super::carry::use_move_site(state, surface);
    // On while a pen that draws waits for a press, not only once its stroke has begun: the window
    // learns that its pointer's samples are wanted only from the frame after it asks, so a
    // stroke that asked at its press would lose the moves of the press's own frame. Off for
    // any other gesture (a finger that selects while a stylus inks), which drags past the
    // threshold as usual.
    // While no tool is chosen only a pen draws, so it is on once a pen is over the canvas: a mouse
    // moving there would otherwise deliver every sample for nothing.
    // The raster pencil inks the same way: its stroke is a run of samples too.
    let inking = create_memo(move || {
        let inks = |tool: Tool| matches!(tool, Tool::Pen | Tool::Pixel(PixelTool::Pencil));
        state.gesture.with(|gesture| match gesture {
            Some(Gesture::Pen { .. }) => true,
            Some(Gesture::Raster { .. }) => state.pen_draws() || inks(state.tool.get()),
            Some(_) => false,
            None => (state.pen_draws() && state.pen_near.get()) || inks(state.tool.get()),
        })
    });
    // What a finger drags with the select tools keeps it (`FingerClaim::keeps_finger`); a second
    // one calls off what a finger draws, and the two move the canvas.
    let selecting = create_memo(move || {
        let selects = state
            .gesture
            .with(|gesture| gesture.as_ref().is_some_and(Gesture::selects));
        selects && state.touching()
    });
    // Move in the palette only while the keyboard could lift a selection (`lift_move`): the
    // tool selects, nothing is being written in, and something selected is not locked.
    let can_lift = create_memo(move || {
        interactive
            && state.tool.get().selects()
            && state.focused_editor.get().is_none()
            && !state.selected_unlocked().is_empty()
    });
    let pastes = [formats::CANVAS_ITEMS, formats::BLOCKS, formats::PNG].map(str::to_owned);
    on_paste(surface, pastes.to_vec(), move |pasted: ClipItem| {
        state.take_paste(pasted)
    });
    let press = beui::styled::Press::new()
        .on_press(move |press: PointerPress| state.press(press))
        .on_secondary_press(move |press: PointerPress| {
            state.secondary_press(press);
            false
        });
    let drag_source =
        beui::styled::DragSource::new(move |press: PointerPress| state.lift_move(press))
            .drag(
                beui::styled::Drag::new()
                    .on_drag(move |press: PointerPress| state.drag(press))
                    .every_sample(inking)
                    .press(
                        press
                            .on_pressed_change(move |active: bool| {
                                if !active {
                                    state.release();
                                }
                            })
                            .on_cancel(move || state.cancel()),
                    ),
            )
            .focusable(true)
            .lifts_on_space(false)
            .can_lift(can_lift)
            .node(*&surface)
            .build();
    view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(move || match (interactive, selecting.get()) {
                (true, true) => FingerClaim::all(),
                (true, false) => FingerClaim::drawing(),
                (false, _) => FingerClaim::none(),
            })}
            on_key={drag_source.on_key(move |press: KeyPress| state.key(press))}
            focusable=true
            tab_stop={interactive}
            cursor={cursor}
            on_hover_move={move |press: PointerPress| {
                state.pen_near.set(press.pen.is_some());
                match state.world_at(press.pos) {
                    Some(world) => state.note_pointer(world, press.pointer),
                    None => state.pointer.set(None),
                }
            }}
            on_hover_change={move |over: bool| {
                if !over {
                    state.pointer.set(None);
                }
            }}
            children={Some(drag_source.face(children))}
        />
    }
}

#[component]
fn CanvasHint(
    state: CanvasState,
    camera: Memo<Option<CanvasView>>,
    stage: Memo<Rect>,
) -> DynamicSegment<CanvasItem> {
    let theme = use_theme();
    let text_scale = use_text_scale();
    let hint = create_memo(move || {
        let empty = state.entities.ids().with(Vec::is_empty);
        let busy = state.gesture.with(Option::is_some);
        (empty && !busy).then(|| Hint {
            color: beui::reactive::resolve_color(theme.text_muted.get()),
            backing: beui::reactive::resolve_color(theme.background.get()),
            text_size: TextSize::Base.at(text_scale.get()),
        })
    });
    let visible = create_memo(move || {
        let visible = camera.get()?.rect_to_canvas(stage.get());
        hint.with(Option::is_some).then_some(visible)
    });
    view! {
        <Show value={visible}>|visible: ReadSignal<Rect>|
            <CanvasItem
                x={move || visible.get().left()}
                y={move || visible.get().top()}
                width={move || visible.get().width().max(1.0)}
                height={move || visible.get().height().max(1.0)}
            >
                <Drawing
                    draw={move || -> Draw {
                        let hint = hint.get();
                        Rc::new(move |painter: &Painter, rect: Rect| {
                            if let Some(hint) = hint.as_ref() {
                                hint.draw(painter, rect);
                            }
                        })
                    }}
                />
            </CanvasItem>
        </Show>
    }
}

#[component]
fn CanvasOverlay(
    state: CanvasState,
    camera: Memo<Option<CanvasView>>,
) -> DynamicSegment<CanvasItem> {
    let theme = use_theme();
    let draw = create_signal::<Draw>(Rc::new(|_, _| {}));
    let bounds = create_signal(None::<Rect>);
    let shown = RefCell::new(None::<Overlay>);
    let scale = create_memo(move || camera.get().map(|camera| camera.scale));
    let drawn_line = create_memo(move || {
        state.gesture.with(|gesture| match gesture {
            Some(Gesture::Create { id, tool, .. }) if tool.draws_a_line() => Some(*id),
            _ => None,
        })
    });
    // The frames that would hold what is carried, if it were let go now: one it goes out of is not
    // among them any more.
    let landing = create_memo(move || {
        (state.gesture).with(|gesture| {
            (gesture.as_ref()).map_or_else(Vec::new, |gesture| state.landing(gesture).frames())
        })
    });
    create_effect(move || {
        let selected = state.selected_members();
        let Some(scale) = scale.get() else {
            return bounds.set(None);
        };
        let selected_path = state.selected_path();
        let mut outlines = super::state::selected_outlines(&selected);
        for frame in landing.get() {
            let frame = state.entities.get(frame);
            outlines.extend(frame.and_then(|frame| super::state::selection_frame(&[frame])));
        }
        let mut overlay = Overlay {
            camera: CanvasView::from_corner(Pos2::ZERO, scale),
            palette: palette(&theme),
            outlines,
            frame: super::state::selection_frame(&selected),
            path: selected_path.as_ref().map(|path| path_grips(path, scale)),
            anchors: drawn_line
                .get()
                .and_then(|id| state.entities.get(id))
                .or_else(|| selected_path.clone())
                .map(|path| state.anchors(&path))
                .unwrap_or_default(),
            group: entered_group_bounds(state),
            resize: state.selection_handles().0,
            rotatable: state.selection_has_unlocked() && state.selection_allows_rotation(),
            selections: state.presence.with(|presence| presence.selections.clone()),
        };
        let reach = overlay.reach().map(|reach| {
            let margin = Overlay::margin(scale);
            let whole = |at: f32| (at * scale).floor() / scale;
            Rect::from_min_max(
                pos2(whole(reach.min.x - margin), whole(reach.min.y - margin)),
                pos2(reach.max.x + margin, reach.max.y + margin),
            )
        });
        bounds.set(reach);
        overlay.camera =
            CanvasView::from_corner(reach.map_or(Pos2::ZERO, |reach| reach.min), scale);
        if shown.borrow().as_ref() == Some(&overlay) {
            return;
        }
        *shown.borrow_mut() = Some(overlay.clone());
        draw.set_unconditionally(Rc::new(move |painter: &Painter, rect: Rect| {
            overlay.draw(&painter.transformed(rect.min.to_vec2(), 1.0))
        }));
    });
    view! {
        <Show value={bounds}>|rect: ReadSignal<Rect>|
            <CanvasItem
                x={create_memo(move || rect.get().left())}
                y={create_memo(move || rect.get().top())}
                width={create_memo(move || rect.get().width().max(f32::EPSILON))}
                height={create_memo(move || rect.get().height().max(f32::EPSILON))}
            >
                <Drawing draw={draw} />
            </CanvasItem>
        </Show>
    }
}

#[component]
fn LiveOverlay(
    state: CanvasState,
    camera: Memo<Option<CanvasView>>,
    stage: Memo<Rect>,
) -> DynamicSegment<CanvasItem> {
    let visible = create_memo(move || {
        let camera = camera.get()?;
        Some((camera.rect_to_canvas(stage.get()), camera.scale))
    });
    let theme = use_theme();
    let draw = create_signal::<Draw>(Rc::new(|_, _| {}));
    let present = create_signal(false);
    let shown = RefCell::new(None::<Live>);
    create_effect(move || {
        let Some((visible, scale)) = visible.get() else {
            return present.set(false);
        };
        let presence = state.presence.get();
        let tool = state.tool.get();
        let live = Live {
            camera: CanvasView::from_corner(visible.min, scale),
            palette: palette(&theme),
            gesture: state.gesture.get(),
            cursors: presence.cursors,
            pen: state.default_style(),
            badge: state
                .pointer
                .get()
                .filter(|pointer| pointer.by == PointerId::Mouse && !tool.selects())
                .map(|pointer| Badge {
                    glyph: tool.glyph(),
                    at: pointer.at,
                }),
        };
        if present.get_untracked() == live.is_empty() {
            present.set(!live.is_empty());
        }
        if shown.borrow().as_ref() == Some(&live) {
            return;
        }
        *shown.borrow_mut() = Some(live.clone());
        draw.set_unconditionally(Rc::new(move |painter: &Painter, rect: Rect| {
            live.draw(
                &painter.transformed(rect.min.to_vec2(), 1.0),
                Rect::from_min_size(Pos2::ZERO, rect.size()),
            )
        }));
    });
    view! {
        <Show value={present}>
            <CanvasItem
                x={move || visible.get().map_or(0.0, |(visible, _)| visible.left())}
                y={move || visible.get().map_or(0.0, |(visible, _)| visible.top())}
                width={move || visible.get().map_or(1.0, |(visible, _)| visible.width().max(1.0))}
                height={move || visible.get().map_or(1.0, |(visible, _)| visible.height().max(1.0))}
            >
                <Drawing draw={draw} />
            </CanvasItem>
        </Show>
    }
}

/// The name over a frame, `height` high, above all the shapes on the canvas.
#[component]
fn FrameNameItem(state: CanvasState, id: Uuid, height: Memo<f32>) -> CanvasItem {
    let entity = entity_of(state, id);
    let bounds = create_memo(move || {
        let Some(entity) = entity.get() else {
            return Rect::ZERO;
        };
        let (frame, height) = (entity_bounds(&entity).rect(), height.get());
        Rect::from_min_size(
            pos2(frame.left(), frame.top() - height),
            Vec2::new(frame.width(), height),
        )
    });
    let theme = use_theme();
    let text_scale = use_text_scale();
    let name = create_memo(move || {
        Some(FrameName {
            name: entity.get()?.text.to_str_lossy().into_owned(),
            color: beui::reactive::resolve_color(theme.text_muted.get()),
            text_size: TextSize::Sm.at(text_scale.get()),
        })
    });
    view! {
        <CanvasItem
            x={move || bounds.get().left()}
            y={move || bounds.get().top()}
            width={move || bounds.get().width().max(1.0)}
            height={move || bounds.get().height().max(1.0)}
            pointer=false
            @test_id={format!("infinite-canvas.frame-name.{id}")}
        >
            <Drawing
                draw={move || -> Draw {
                    let name = name.get();
                    Rc::new(move |painter: &Painter, rect: Rect| {
                        if let Some(name) = name.as_ref() {
                            name.draw(painter, rect);
                        }
                    })
                }}
            />
        </CanvasItem>
    }
}

/// What a frame draws where it is among the rest: its background and outline, and the grid from its
/// own corner on, which goes along with it.
#[component]
fn FrameItem(state: CanvasState, id: Uuid, chrome: Chrome) -> CanvasItem {
    let entity = state.entities.watch(id).drawn();
    let bounds = create_memo(move || {
        entity
            .get()
            .map_or(Rect::ZERO, |entity| item_bounds(&entity))
    });
    let frame = create_memo(move || {
        let entity = entity.get();
        let frame = entity.map_or(Rect::ZERO, |entity| entity_bounds(&entity).rect());
        frame.translate(-bounds.get().min.to_vec2())
    });
    let theme = use_theme();
    let colors = create_memo(move || {
        let palette = palette(&theme);
        let fill = entity.with(|entity| entity.as_ref().and_then(|entity| entity.style.filled()));
        (frame_fill(fill, &palette), palette.border)
    });
    let size = create_memo(move || frame.get().size());
    let tiles = create_memo(move || {
        let look = chrome.grid.get();
        look.map_or_else(Vec::new, |look| {
            look.tiles(Rect::from_min_size(Pos2::ZERO, size.get()))
        })
    });
    let dotted = create_memo(move || tiles.with(|tiles| !tiles.is_empty()));
    let view = create_memo(move || {
        let corner = Pos2::ZERO - frame.get().min.to_vec2();
        Some(CanvasView::from_corner(corner, 1.0))
    });
    view! {
        <CanvasItem
            x={move || bounds.get().left()}
            y={move || bounds.get().top()}
            width={move || bounds.get().width().max(1.0)}
            height={move || bounds.get().height().max(1.0)}
            scales=true
            pointer=false
            @test_id={format!("infinite-canvas.entity.{id}")}
        >
            <Layers>
                <Drawing
                    draw={move || -> Draw {
                        let (frame, (fill, border)) = (frame.get(), colors.get());
                        let hairline = chrome.hairline.get();
                        Rc::new(move |painter: &Painter, rect: Rect| {
                            let frame = frame.translate(rect.min.to_vec2());
                            painter.rect_filled(frame, 0.0, fill);
                            if let Some(width) = hairline {
                                painter.rect_stroke(frame, 0.0, width, border);
                            }
                        })
                    }}
                />
                <Show value={dotted}>
                    <Canvas view>
                        <ForEach value={tiles}>|tile: GridTile|
                            <GridTileItem tile look={chrome.grid} within={Some(size)} />
                        </ForEach>
                    </Canvas>
                </Show>
            </Layers>
        </CanvasItem>
    }
}

#[component]
fn PieceItem(state: CanvasState, piece: ReadSignal<Piece>, chrome: Chrome) -> CanvasItem {
    match piece.get_untracked() {
        Piece::Built(id) if state.entities.is_frame(id) => view! {
            <FrameItem state id chrome />
        },
        Piece::Built(id) => view! {
            <EntityShape state id />
        },
        Piece::StandIns(..) => {
            let of = create_memo(move || match piece.get() {
                Piece::StandIns(_, run) => run,
                Piece::Built(_) | Piece::Plane(..) => Vec::new(),
            });
            view! {
                <StandIns state of />
            }
        }
        Piece::Plane(frame, ..) => view! {
            <PlaneItem state frame piece chrome />
        },
    }
}

/// What is drawn on the plane of `frame`: moving the frame moves this one item.
#[component]
fn PlaneItem(
    state: CanvasState,
    frame: Uuid,
    piece: ReadSignal<Piece>,
    chrome: Chrome,
) -> CanvasItem {
    let window = create_memo(move || {
        piece.with(|piece| match piece {
            Piece::Plane(_, window, _) => *window,
            _ => Rect::ZERO,
        })
    });
    let held = create_memo(move || match piece.get() {
        Piece::Plane(_, _, held) => held,
        _ => Vec::new(),
    });
    let origin = state.entities.watch(frame).origin();
    // At whole points, to which a node's place is rounded: the camera has the rest.
    let placed = create_memo(move || {
        let (at, window) = (origin.get(), window.get());
        Rect::from_min_size(
            pos2(
                (at.x + window.left()).floor(),
                (at.y + window.top()).floor(),
            ),
            Vec2::new(window.width().ceil(), window.height().ceil()),
        )
    });
    let view = create_memo(move || {
        let (at, placed) = (origin.get(), placed.get());
        let corner = pos2(placed.left() - at.x, placed.top() - at.y);
        Some(CanvasView::from_corner(corner, 1.0))
    });
    view! {
        <CanvasItem
            x={move || placed.get().left()}
            y={move || placed.get().top()}
            width={move || placed.get().width()}
            height={move || placed.get().height()}
            scales=true
        >
            <Canvas view>
                <ForEach
                    value={held}
                    key={|piece: &Piece| piece.key()}
                >|piece: ReadSignal<Piece>|
                    <PieceItem state piece chrome />
                </ForEach>
            </Canvas>
        </CanvasItem>
    }
}

/// How the text of an entity that has some is shown.
#[derive(Clone, Copy, PartialEq)]
enum Wording {
    /// Painted with its shape, as nobody writes in it: a text area takes ten times the memory.
    Painted,
    Area,
}

#[component]
fn EntityShape(state: CanvasState, id: Uuid) -> CanvasItem {
    let entity = state.entities.watch(id).drawn();
    let editing = create_memo(move || state.editing_text.get() == Some(id));
    let wording = create_memo(move || {
        entity.with(|entity| {
            let entity = entity.as_ref().filter(|entity| writes(entity))?;
            let empty = entity.text.is_empty();
            let area = editing.get() || state.peer_writes(id) || empty || !is_plain(entity);
            let worded = entity.shape == CanvasShape::Text
                || !empty
                || entity.misread.is_some()
                || editing.get();
            worded.then_some(match area {
                true => Wording::Area,
                false => Wording::Painted,
            })
        })
    });
    component_accessibility(create_memo(move || {
        let painted = wording.get() == Some(Wording::Painted);
        entity.with(|entity| match entity.as_ref().filter(|_| painted) {
            Some(entity) => {
                let mut node = Node::new(Role::Label);
                node.set_value(entity.text.to_str_lossy().into_owned());
                node
            }
            None => Node::new(Role::GenericContainer),
        })
    }));
    let bounds = create_memo(move || {
        let Some(entity) = entity.get() else {
            return Rect::ZERO;
        };
        match wording.get() {
            Some(_) => item_bounds(&entity).union(text_region(&entity)),
            None => item_bounds(&entity),
        }
    });
    let drawing = create_memo(move || {
        let freehand = entity.with(|entity| {
            entity
                .as_ref()
                .is_some_and(|entity| entity.shape == CanvasShape::Freehand)
        });
        freehand && state.being_drawn(id)
    });
    let raster = state.entities.watch(id).raster();
    let image = create_memo(move || raster.with(|raster| raster.as_ref().map(raster_image)));
    let raster_profile = rastering(state);
    let guided = create_memo(move || {
        !state.previewing() && raster_profile.get() && raster.with(Option::is_some)
    });
    let thumbhash = create_memo(move || state.thumbhash_of(reference_of(&entity.get()?)?));
    let placeholder = create_memo(move || thumbhash.get().and_then(|thumbhash| thumbhash.decode()));
    let theme = use_theme();
    let draw = create_signal::<Draw>(Rc::new(|_, _| {}));
    let shown = RefCell::new(None::<EntityPaint>);
    let sketched = RefCell::new(None::<(SketchKey, Sketch, Option<(Pos2, Rc<Sketch>)>)>);
    let inked = RefCell::new(None::<LiveStroke>);
    create_effect(move || {
        let Some(entity) = entity.get() else {
            return;
        };
        let corner = bounds.get().min;
        let drawing = drawing.get();
        let sketch = match drawing {
            true => {
                *sketched.borrow_mut() = None;
                let width = entity.style.stroke_width.max(0.1);
                let mut inked = inked.borrow_mut();
                let live = match inked.as_mut() {
                    Some(live) if live.size() == width => live,
                    _ => inked.insert(LiveStroke::new(width)),
                };
                let pieces = live.draw(freehand::inked(&entity.world_stroke(), point));
                Rc::new(Sketch::painted(pieces).translated(Vec2::new(-corner.x, -corner.y)))
            }
            false => {
                *inked.borrow_mut() = None;
                let key = SketchKey::of(&entity, drawing);
                let mut held = sketched.borrow_mut();
                if held.as_ref().is_none_or(|(held_key, ..)| *held_key != key) {
                    *held = Some((key, Sketch::of(&entity, drawing), None));
                }
                let Some((_, world, placed)) = held.as_mut() else {
                    return;
                };
                match placed {
                    Some((at, sketch)) if *at == corner => Rc::clone(sketch),
                    _ => {
                        let sketch = Rc::new(world.translated(Vec2::new(-corner.x, -corner.y)));
                        *placed = Some((corner, Rc::clone(&sketch)));
                        sketch
                    }
                }
            }
        };
        let reference = reference_of(&entity);
        let label = reference.and_then(|reference| state.label_of(reference));
        let missing = match reference {
            Some(_) => state.unlabeled(),
            None => "Broken link".to_owned(),
        };
        let paint = EntityPaint {
            sketch,
            covered: state.child_state(entity.id).available,
            written: wording.get() == Some(Wording::Painted),
            camera: CanvasView::from_corner(corner, 1.0),
            palette: palette(&theme),
            title: label
                .as_ref()
                .map(|label| label.name.clone())
                .unwrap_or(missing),
            glyph: label.as_ref().and_then(be_sdk_beui::label_glyph),
            automatic: label.is_some_and(|label| label.automatic),
            placeholder: placeholder.get(),
            raster: image.get(),
            entity,
        };
        if shown.borrow().as_ref() == Some(&paint) {
            return;
        }
        *shown.borrow_mut() = Some(paint.clone());
        draw.set_unconditionally(Rc::new(move |painter: &Painter, _rect| paint.draw(painter)));
    });
    view! {
        <CanvasItem
            x={move || bounds.get().left()}
            y={move || bounds.get().top()}
            width={move || bounds.get().width().max(1.0)}
            height={move || bounds.get().height().max(1.0)}
            scales=true
            pointer={editing}
            @test_id={format!("infinite-canvas.entity.{id}")}
        >
            <Layers>
                <Drawing draw={draw} />
                <Show value={guided}>
                    <RasterGuideDrawing state entity raster item={bounds} />
                </Show>
                <Show value={move || wording.get() == Some(Wording::Area)}>
                    <EntityText state id entity outer={bounds} editing />
                </Show>
            </Layers>
        </CanvasItem>
    }
}

#[component]
fn EntityEmbed(state: CanvasState, id: Uuid, scale: Memo<f32>) -> CanvasItem {
    let entity = entity_of(state, id);
    let bounds = create_memo(move || entity.get().map(content_bounds).unwrap_or(Rect::ZERO));
    let target = create_memo(move || {
        let entity = entity.get().filter(|entity| !entity.is_hidden())?;
        let id = reference_of(&entity)?;
        let block_type = state.block_type_of(id)?;
        Some(ChildTarget::new(id, block_type))
    });
    let rotation = create_memo(move || {
        entity
            .get()
            .map_or(0.0, |entity| entity.transform().rotation)
    });
    let opacity = create_memo(move || {
        entity
            .get()
            .map_or(1.0, |entity| entity.style.opacity.clamp(0.0, 1.0))
    });
    let large = create_memo(move || {
        let side = entity.with(|entity| entity.as_ref().map_or(0.0, embedded_side));
        side * scale.get() >= LEAST_EMBEDDED
    });
    let mode = create_memo(move || match entity.get() {
        Some(entity) => match entity.shape {
            CanvasShape::Editor => match state.entered.get().mode(id) {
                Some(active) => active,
                None => match (
                    state.shows_preview(id),
                    state.works_in_place(id) && large.get(),
                ) {
                    (true, _) => ChildMode::Preview,
                    (false, true) => ChildMode::InPlace,
                    (false, false) => ChildMode::Passive,
                },
            },
            _ => ChildMode::Preview,
        },
        None => ChildMode::Preview,
    });
    let intrinsic = create_memo(move || {
        entity
            .get()
            .and_then(|entity| state.assigned_intrinsic(&entity))
    });
    let punch = create_memo(move || state.child_state(id).available);
    on_cleanup(move || state.forget_child(id));
    let editor = state.editor();
    let linked = create_memo(move || entity.get().as_ref().and_then(reference_of).is_some());
    let shown = create_memo(move || match linked.get() {
        true => bounds.get(),
        false => Rect::ZERO,
    });
    let least = create_memo(move || match linked.get() {
        true => 1.0,
        false => 0.0,
    });
    view! {
        <CanvasItem
            x={move || shown.get().left()}
            y={move || shown.get().top()}
            width={move || shown.get().width().max(least.get())}
            height={move || shown.get().height().max(least.get())}
        >
            <Show
                value={linked}
                fallback={|| view! {
                    <Frame />
                }}
            >
                <ChildBlock
                    editor={editor}
                    block={target}
                    mode={mode}
                    punch={punch}
                    rotation={rotation}
                    opacity={opacity}
                    intrinsic={intrinsic}
                    on_state={move |child: ChildState| state.report_child(id, child)}
                />
            </Show>
        </CanvasItem>
    }
}

fn path_grips(path: &CanvasEntity, scale: f32) -> PathGrips {
    let world = path.world_points();
    PathGrips {
        outline: flattened(&world),
        points: world.iter().map(|point| point.at()).collect(),
        middles: path_middles(path, scale)
            .into_iter()
            .map(|(_, at)| at)
            .collect(),
    }
}

fn entered_group_bounds(state: CanvasState) -> Option<WorldRect> {
    let group = state.entered_group.get()?;
    state.entities.track_edits();
    state
        .entities
        .get_untracked(group)
        .as_ref()
        .map(entity_bounds)
}

fn entity_of(state: CanvasState, id: Uuid) -> Memo<Option<CanvasEntity>> {
    create_memo(move || state.entities.get(id))
}

pub(crate) fn palette(theme: &be_sdk_beui::beui::styled::ThemeStore) -> Palette {
    let selection = beui::reactive::resolve_color(theme.accent.get());
    Palette {
        auto: beui::reactive::resolve_color(theme.text.get()),
        background: beui::reactive::resolve_color(theme.background.get()),
        surface: beui::reactive::resolve_color(theme.surface.get()),
        control: beui::reactive::resolve_color(theme.control.get()),
        border: beui::reactive::resolve_color(theme.border.get()),
        muted: beui::reactive::resolve_color(theme.text_muted.get()),
        shade: beui::reactive::resolve_color(theme.shade.get()),
        selection,
        selecting: match theme.lined.get() {
            true => Color32::TRANSPARENT,
            false => selection.scale_alpha(SELECTING_ALPHA),
        },
    }
}

const SELECTING_ALPHA: f32 = 0.11;

fn content_bounds(entity: CanvasEntity) -> Rect {
    match entity.shape {
        CanvasShape::Block | CanvasShape::Image => {
            let size = Vec2::new(
                entity.transform().size.x.max(MIN_SIZE),
                entity.transform().size.y.max(MIN_SIZE),
            );
            Rect::from_min_max(
                pos2(
                    entity.transform().center.x - size.x / 2.0,
                    entity.transform().center.y - size.y / 2.0,
                ),
                pos2(
                    entity.transform().center.x + size.x / 2.0,
                    entity.transform().center.y + size.y / 2.0,
                ),
            )
        }
        CanvasShape::Editor => direct_editor_layout(&entity)
            .map(|layout| layout.content.rect())
            .unwrap_or(Rect::ZERO),
        _ => Rect::ZERO,
    }
}

fn reference_of(entity: &CanvasEntity) -> Option<Uuid> {
    entity.block.filter(|_| entity.shape.embeds_block())
}

/// The box an entity is painted in: what it draws, with room for its softened edges.
pub(crate) fn item_bounds(entity: &CanvasEntity) -> Rect {
    drawn_bounds(entity).expanded(ITEM_MARGIN).rect()
}
