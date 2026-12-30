use be_sdk_beui::beui::canvas::{Bleed, Canvas, CanvasItem, Interactive};
use be_sdk_beui::{EditorExt, LiveExt};
use std::rc::Rc;

use be_sdk_beui::Arrival;
use be_sdk_beui::beui::drag;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    Color32, CursorIcon, Direction, Justify, Key, KeyPress, NodeId, PointerPress, Pos2, Rect, Vec2,
};
use be_type_map::{MapColor, MapCoordinate, MapPoint};
use uuid::Uuid;

use crate::geo::MapView;
use crate::points::{self, Marker};
use crate::tiles::TileId;

use super::labels::{self, MapLabel};
use super::state::MapState;
use super::tiles::{self, Tile};
use beui::ClipItem;
use beui::clipboard::formats;
use beui::styled::gestures;

pub(crate) const REGION_COLOR: Color32 = Color32::from_rgb(245, 180, 60);
/// On two lines where there is no room for one.
const ATTRIBUTION: [&str; 2] = ["OpenFreeMap © OpenMapTiles", "Data from OpenStreetMap"];
const HALO: Color32 = Color32::from_rgba_unmultiplied(255, 255, 255, 200);

#[component]
pub(crate) fn MapCanvas(state: MapState) -> NodeId {
    let tiles_changed = state.tiles_changed;
    let sized = state.editor().world().signal();
    let laid_out = state.editor().placed().signal();
    let world = create_memo(move || {
        state.displayed_region.track();
        sized.track();
        laid_out.track();
        state.anchor.track();
        state.view()
    });
    let camera = create_memo(move || state.camera());
    let scale = create_memo(move || camera.get().map_or(1.0, |camera| camera.scale));
    let visible = create_memo(move || {
        sized.track();
        state.drawn()
    });
    let covering = create_memo(move || {
        let (world, visible, scale) = (world.get(), visible.get(), scale.get());
        match state.sized() {
            true => tiles::covering(world, visible, scale),
            false => Vec::new(),
        }
    });
    create_effect(move || {
        let shown = covering.get();
        untrack(|| state.use_tiles(&shown));
    });

    let measures = Rc::new(labels::Measures::default());
    let device = pixels_per_point();
    let text_scale = use_text_scale();
    let candidates = create_memo(move || {
        tiles_changed.track();
        let covering = covering.get();
        let (world, scales) = (world.get(), (text_scale.get(), device.get()));
        state.with_tiles(|held| {
            let sources = labels::sources(held, &covering);
            Rc::new(labels::candidates(held, &sources, world, &measures, scales))
        })
    });
    let decluttered =
        create_memo(move || Rc::new(labels::declutter(&candidates.get(), scale.get())));
    let shown_labels =
        create_memo(move || labels::shown(&decluttered.get(), visible.get(), scale.get()));
    let label_keys = create_memo(move || {
        shown_labels.with(|shown| shown.iter().map(labels::Label::key).collect::<Vec<_>>())
    });
    let by_key = create_memo(move || shown_labels.with(|shown| labels::by_key(shown)));

    let outline = create_memo(move || {
        let view = world.get();
        state
            .preview_region
            .get()
            .map(|preview| view.region_rect(preview))
    });
    let has_region = create_memo(move || outline.with(Option::is_some));
    let region_rect = create_memo(move || outline.get().unwrap_or(Rect::ZERO));

    let points = state.points;
    let ids = create_memo(move || {
        points
            .get()
            .iter()
            .map(|point| point.id)
            .collect::<Vec<Uuid>>()
    });
    let selection = create_selector(move || state.selected.get());

    let content = NodeRef::new();
    state.editor().frame(&content);
    let canvas = NodeRef::new();
    state.editor().name_canvas(&canvas);

    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Frame @node_ref={&content}>
                    <Bleed>
                        <MapSurface state={state}>
                            <Canvas @node_ref=&canvas view={camera} @test_id={"map.canvas"}>
                                <ForEach value={covering}>|tile: TileId| {
                                    let world = world;
                                    let scale = scale;
                                    view! {
                                        <Tile state tile world scale underlay=true />
                                    }
                                }</ForEach>
                                <ForEach value={covering}>|tile: TileId| {
                                    let scale = scale;
                                    view! {
                                        <Tile state tile world scale />
                                    }
                                }</ForEach>
                                <ForEach value={label_keys}>|key: labels::LabelKey|
                                    <MapLabel key shown={by_key} scale />
                                </ForEach>
                                <RegionOutline shown={has_region} rect={region_rect} />
                                <ForEach value={ids}>|id: Uuid| {
                                    let selected = selection.memo(move || Some(id));
                                    let world = world;
                                    let scale = scale;
                                    view! {
                                        <PointMarker state id selected world scale />
                                    }
                                }</ForEach>
                                <ArrivingMarker state canvas world scale />
                            </Canvas>
                        </MapSurface>
                    </Bleed>
                </Frame>
            </ListItem>
            <Attribution />
        </List>
    }
}

#[component]
fn RegionOutline(shown: Memo<bool>, rect: Memo<Rect>) -> DynamicSegment<CanvasItem> {
    let x = create_memo(move || rect.get().left());
    let y = create_memo(move || rect.get().top());
    let width = create_memo(move || rect.get().width());
    let height = create_memo(move || rect.get().height());
    view! {
        <Show value={shown}>
            <CanvasItem x={x} y={y} width={width} height={height}>
                <Frame
                    border={Border::new(ColorRole::Custom(REGION_COLOR.into())).width(Stroke::Focus)}
                />
            </CanvasItem>
        </Show>
    }
}

#[component]
fn PointMarker(
    state: MapState,
    id: Uuid,
    selected: Memo<bool>,
    world: Memo<MapView>,
    scale: Memo<f32>,
) -> CanvasItem {
    let point = create_memo(move || state.points.get().into_iter().find(|point| point.id == id));
    let tip = create_memo(move || {
        let view = world.get();
        point
            .get()
            .map(|point: MapPoint| view.position(point.position))
            .unwrap_or(Pos2::ZERO)
    });
    let color = create_memo(move || {
        point.get().map_or(Color32::TRANSPARENT, |point| {
            points::marker_color(point.color)
        })
    });
    let label = create_memo(move || {
        point
            .get()
            .map_or_else(String::new, |point| state.name_of(point.block_id))
    });
    view! {
        <Marker tip={tip} scale={scale} color={color} selected={selected} label={label} />
    }
}

/// Takes what is dragged onto the map from elsewhere at the point under the pointer, where it
/// shows the marker it would add.
#[component]
fn ArrivingMarker(
    state: MapState,
    canvas: NodeRef,
    world: Memo<MapView>,
    scale: Memo<f32>,
) -> DynamicSegment<CanvasItem> {
    let site = use_drop_site(
        Func::new(move |arrival: Arrival| state.takes(&arrival)),
        Func::new(move |_: Arrival| {
            drag::custom(canvas, move |_, at| Some(state.place_at(at.pos)))
        }),
        Callback::new(move |(arrival, at): (Arrival, MapCoordinate)| {
            state.take_arrival(&arrival, at);
        }),
    );
    let tip = create_memo(move || {
        let over = site.over.get();
        over.map_or(Pos2::ZERO, |at| world.get().position(at))
    });
    view! {
        <Show value={move || site.over.with(Option::is_some)}>
            <Marker
                tip={tip}
                scale={scale}
                color={points::marker_color(MapColor::Default)}
                selected=true
                label={String::new()}
                @test_id={"map.arriving"}
            />
        </Show>
    }
}

#[component]
fn Attribution() -> NodeId {
    view! {
        <Frame fill={ColorRole::Custom(HALO.into())} padding={Padding::horizontal(Space::Sm)}>
            <List direction=Direction::Horizontal justify=Justify::End wrap=true spacing=Space::Xs>
                <ForEach value={ATTRIBUTION.to_vec()}>|part: &'static str|
                    <Text style=TextStyle::CAPTION>{part}</Text>
                </ForEach>
            </List>
        </Frame>
    }
}

#[component]
fn MapSurface(state: MapState, children: Option<Child>) -> NodeId {
    let pan = gestures::pan_zoom(
        move |delta: Vec2| state.pan(delta),
        Callback::empty(),
        || (1.0, 1.0),
    );
    let surface = NodeRef::new();
    on_paste(
        surface,
        vec![formats::PNG.to_owned()],
        move |pasted: ClipItem| state.take_paste(pasted),
    );
    let press = beui::styled::Press::new()
        .on_press(move |press: PointerPress| state.press(press.pos))
        .listening(pan.pointer);
    let gesture = beui::styled::Drag::new()
        .on_drag(move |press: PointerPress| state.drag(press.pos))
        .press(press.on_pressed_change(move |active: bool| {
            if !active {
                state.release();
            }
        }));
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @node_ref=&surface
            focusable=true
            on_key={move |press: KeyPress| {
                if (press.key == Key::Delete || press.key == Key::Backspace)
                    && let Some(id) = state.selected.get_untracked() {
                        state.remove_point(id);
                        return true;
                    }
                false
            }}
            cursor=CursorIcon::Default
            on_wheel={pan.wheel}
            children={children}
        />
    }
}
