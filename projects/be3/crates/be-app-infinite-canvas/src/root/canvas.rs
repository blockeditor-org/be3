use be_sdk_beui::beui::CanvasView;
use be_sdk_beui::beui::canvas::{Bleed, Canvas, CanvasItem, Drawing, Interactive, PanZoom};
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
use be_sdk_beui::{ChildBlock, ChildMode, ChildState, ChildTarget};
use uuid::Uuid;

use crate::geometry::*;

use super::arrival::ArrivingCard;
use super::entities::{Embedding, LEAST_EMBEDDED, Piece, stepped};
use super::grid::{GridLook, GridTile, GridTileItem, zoom_step};
use super::menu::CanvasMenu;
use super::overlay::{Badge, FrameName, Hint, Live, Overlay, PathGrips};
use super::paint::{Beneath, EntityPaint, Palette, drawn_bounds, frame_fill};
use super::raster::{RasterGuideDrawing, raster_image, rastering};
use super::sketch::{Sketch, SketchKey};
use super::stand_in::StandIns;
use super::state::{CanvasState, Gesture, Tool};
use super::text::{EntityText, WrittenText, is_plain, text_region, writes};
use crate::freehand::{self, LiveStroke};
use crate::raster::PixelTool;
use beui::clipboard::formats;
use beui::{ClipItem, Color32};

const ITEM_MARGIN: f32 = 2.0;

#[component]
pub(crate) fn CanvasStage(state: CanvasState) -> NodeId {
    let canvas = NodeRef::new();
    let seen = create_memo(move || state.seen());
    let camera = state.view;
    let clear = create_memo(move || {
        let view = camera.get().filter(|_| seen.get().is_positive());
        view.zip(state.camera).map_or_else(
            || seen.get(),
            |(view, camera)| view.rect_to_screen(camera.clear().get()),
        )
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
        (state.editing_text.get().into_iter())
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
        let large = |entity: &Embedding| {
            let least = match held.contains(&entity.id) {
                true => LEAST_EMBEDDED * HELD,
                false => LEAST_EMBEDDED,
            };
            entity.side * scale >= least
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
    let previewing = state.previewing();
    let framed = create_memo(move || {
        let frames = state.entities.frames();
        frames.with(|frames| frames.iter().any(|frame| !frame.is_hidden()))
    });
    let chrome = Chrome::new(state, zoom, embedding);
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
    let world = view! {
        <CanvasMenu state disabled={previewing}>
            <Frame fill={outside_frames}>
                <CanvasSurface state={state}>
                    <KeepAlive keep={embedding}>
                        <Canvas
                            @node_ref=&canvas
                            view={camera}
                            on_reveal={reveal_by(state)}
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
                            {(!previewing).then(|| view! {
                                <CanvasHint state={state} camera={camera} stage={clear} />
                                <ArrivingCard state={state} />
                                <CanvasOverlay state={state} camera={camera} />
                                <LiveOverlay state={state} camera={camera} stage={seen} />
                            })}
                        </Canvas>
                    </KeepAlive>
                </CanvasSurface>
            </Frame>
        </CanvasMenu>
    };
    create_effect(move || {
        if let Some(stage) = follow_window_rect(canvas.get()) {
            state.set_stage(stage);
        }
    });
    match state.camera {
        Some(camera) => view! {
            <Frame>
                <PanZoom @test_id="infinite-canvas.stage" camera focusable=false>{world}</PanZoom>
            </Frame>
        },
        None => view! {
            <Frame>
                <Bleed>{world}</Bleed>
            </Frame>
        },
    }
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

/// Pans what is to be seen into view: part of the way with each frame, as each layout says how far
/// it still is.
fn reveal_by(state: CanvasState) -> Callback<Vec2> {
    let left = StoredCell::new(Vec2::ZERO);
    let pan = move |by: Vec2| {
        if let Some(camera) = state.camera {
            camera.pan(by);
        }
    };
    let frames = create_animation(
        move |_| {
            let step = left.replace(Vec2::ZERO);
            pan(step);
            step != Vec2::ZERO
        },
        move || pan(left.replace(Vec2::ZERO)),
    );
    Callback::new(move |delta: Vec2| {
        let step = delta * REVEAL_STEP;
        match motion().animates() && step.length() >= 1.0 {
            true => {
                left.set(step);
                frames.start();
            }
            false => pan(delta),
        }
    })
}

/// The entities whose block the canvas shows by its app.
type Embeds = Selector<Uuid, be_lib_stable_hash::HashSet<Uuid>>;

/// What every item of the canvas is told, those on a frame's plane too: as one, for frames nest as
/// deep as a document does.
#[derive(Clone, Copy)]
struct Chrome {
    grid: Memo<Option<GridLook>>,
    /// About a point on screen, None in a preview.
    hairline: Memo<Option<f32>>,
    embeds: Embeds,
}

impl Chrome {
    fn new(state: CanvasState, zoom: Signal<Option<f32>>, embedding: Memo<Vec<Uuid>>) -> Self {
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
            embeds: create_set_selector(move || {
                embedding.with(|embedding| embedding.iter().copied().collect())
            }),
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
    // one calls off what a finger draws or its pan, and the two move the canvas.
    let selecting = create_memo(move || {
        let selects = state
            .gesture
            .with(|gesture| gesture.as_ref().is_some_and(Gesture::selects));
        selects && state.touching()
    });
    // Move in the palette only while the keyboard could lift a selection (`lift_move`): the
    // tool selects, nothing is being written in, and something selected is not locked.
    let can_lift = create_memo(move || {
        interactive && state.tool.get().selects() && !state.selected_unlocked().is_empty()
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
                    .on_held(move |press: PointerPress| state.hold_still(press))
                    .on_drag_end(move |end: DragEnd| {
                        if let Some(camera) = state.camera {
                            camera.throw(end);
                        }
                    })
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
                // Held still it is the canvas's too: no finger opens a menu there.
                (true, true) => FingerClaim::all().held(),
                (true, false) => FingerClaim::drawing().held(),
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
        // The others select by whatever they are dragged from.
        let handles = !matches!(state.tool.get(), Tool::Box | Tool::Lasso);
        let selected_path = state.selected_path().filter(|_| handles);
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
            resizable: handles && state.selection_has_unlocked(),
            rotatable: handles
                && state.selection_has_unlocked()
                && state.selection_allows_rotation(),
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
            <EntityShape state id embeds={chrome.embeds} />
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
    // Built once what is around it is. Frames nest as deep as a document does, and a plane built
    // inside the building of the one around it would take the stack of all of them.
    let around = create_signal(false);
    create_effect(move || around.set(true));
    let held = create_memo(move || match piece.get() {
        Piece::Plane(_, _, held) if around.get() => held,
        _ => Vec::new(),
    });
    let origin = state.entities.watch(frame).origin();
    let placed = create_memo(move || {
        let (at, window) = (origin.get(), window.get());
        window.translate(Vec2::new(at.x, at.y))
    });
    let view = move || Some(CanvasView::from_corner(window.get().min, 1.0));
    view! {
        <CanvasItem
            x={move || placed.get().left()}
            y={move || placed.get().top()}
            width={move || placed.get().width()}
            height={move || placed.get().height()}
            scales=true
        >
            <Canvas view={view}>
                <ForEach value={held} key={|piece: &Piece| piece.key()}>|piece: ReadSignal<Piece>|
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
fn EntityShape(state: CanvasState, id: Uuid, embeds: Embeds) -> CanvasItem {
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
        entity.with(|entity| match entity.as_ref() {
            Some(entity) if painted => {
                let mut node = Node::new(Role::Label);
                node.set_value(entity.text.to_str_lossy().into_owned());
                node
            }
            Some(entity) if entity.shape == CanvasShape::Block => {
                let mut node = Node::new(Role::Link);
                node.set_label(state.name_of(entity.block));
                node
            }
            _ => Node::new(Role::GenericContainer),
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
    let shows_block = entity.with_untracked(|entity| {
        entity
            .as_ref()
            .is_some_and(|entity| entity.shape == CanvasShape::Block)
    });
    let raster = state.entities.watch(id).raster();
    let image = create_memo(move || raster.with(|raster| raster.as_ref().map(raster_image)));
    let raster_profile = rastering(state);
    let guided = create_memo(move || {
        !state.previewing() && raster_profile.get() && raster.with(Option::is_some)
    });
    let beneath = create_memo(move || {
        entity.with(|entity| {
            entity
                .as_ref()
                .map_or(Beneath::Nothing, |entity| state.beneath(entity))
        })
    });
    let theme = use_theme();
    let draw = create_signal::<Draw>(Rc::new(|_, _| {}));
    let shown = RefCell::new(None::<EntityPaint>);
    let sketched = RefCell::new(None::<(SketchKey, Sketch, Option<(Pos2, Rc<Sketch>)>)>);
    let inked = RefCell::new(None::<LiveStroke>);
    let words = Rc::new(WrittenText::default());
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
        let paint = EntityPaint {
            sketch,
            words: Rc::clone(&words),
            beneath: beneath.get(),
            written: wording.get() == Some(Wording::Painted),
            camera: CanvasView::from_corner(corner, 1.0),
            palette: palette(&theme),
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
                {shows_block.then(|| view! {
                    <Show value={embeds.memo(move || id)}>
                        <PicturePlace state id outer={bounds} />
                    </Show>
                })}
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

/// The picture of the block an entity shows, where it goes in the entity's item, which is `outer`.
/// It is kept while the canvas shows the block, whichever item it is in: one moved to another plane is
/// another item. It is laid out at the block's own size and scaled into its place, as a node's own
/// size is rounded to whole points, which close to are many pixels.
#[component]
fn PicturePlace(state: CanvasState, id: Uuid, outer: Memo<Rect>) -> NodeId {
    let entity = state.entities.watch(id).drawn();
    let size = embed_size(state, entity);
    let view = create_memo(move || {
        let place = state.picture_rect(&entity.get()?);
        let corner = place.min - outer.get().min;
        Some(CanvasView::new(
            Pos2::ZERO + corner,
            place.width() / size.get().x,
        ))
    });
    view! {
        <Canvas view>
            <CanvasItem
                x=0.0
                y=0.0
                width={move || size.get().x}
                height={move || size.get().y}
                scales=true
            >
                <Kept key={id}>
                    <EntityPicture state id />
                </Kept>
            </CanvasItem>
        </Canvas>
    }
}

fn embed_size(state: CanvasState, entity: Memo<Option<CanvasEntity>>) -> Memo<Vec2> {
    create_memo(move || {
        let entity = entity.get();
        entity.map_or(Vec2::splat(1.0), |entity| state.embed_size(&entity))
    })
}

/// The picture of the block an entity shows, on the colour of a page where it needs one: the two turn
/// and fade as one.
#[component]
fn EntityPicture(state: CanvasState, id: Uuid) -> NodeId {
    let entity = state.entities.watch(id).drawn();
    let target = create_memo(move || {
        let entity = entity.get().filter(|entity| !entity.is_hidden())?;
        let id = embedded(&entity)?;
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
    let size = embed_size(state, entity);
    let page =
        create_memo(
            move || match entity.get().is_some_and(|entity| state.has_page(&entity)) {
                true => ColorRole::Background,
                false => ColorRole::None,
            },
        );
    on_cleanup(move || state.forget_child(id));
    view! {
        <Frame opacity={opacity} rotate={rotation}>
            <Layers>
                <Frame fill={page} />
                <ChildBlock
                    editor={state.editor()}
                    block={target}
                    mode=ChildMode::Preview
                    labelled=false
                    intrinsic={move || Some(size.get())}
                    on_state={move |child: ChildState| state.report_child(id, child)}
                />
            </Layers>
        </Frame>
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

/// The box an entity is painted in: what it draws, with room for its softened edges.
pub(crate) fn item_bounds(entity: &CanvasEntity) -> Rect {
    drawn_bounds(entity).expanded(ITEM_MARGIN).rect()
}
