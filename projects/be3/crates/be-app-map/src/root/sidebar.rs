use be_sdk_beui::beui::Color32;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_CIRCLE, ICON_LOCATE_FIXED, ICON_TRASH};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{ChildBlock, ChildMode, ChildTarget, OpenRequest};
use be_type_map::Map;
use be_type_map::{MAX_LATITUDE, MapColor, MapPoint};
use beui::Overflow;
use uuid::Uuid;

use crate::points::marker_color;

use super::state::MapState;
use beui::{Align, Direction};

const PREVIEW_HEIGHT: Size = Size::Custom(130.0);

const MAX_LONGITUDE: f64 = 180.0;

const COLOR_PRESETS: [(&str, MapColor); 5] = [
    ("Default", MapColor::Default),
    (
        "Orange",
        MapColor::Rgb {
            red: 240,
            green: 140,
            blue: 0,
        },
    ),
    (
        "Green",
        MapColor::Rgb {
            red: 47,
            green: 158,
            blue: 68,
        },
    ),
    (
        "Blue",
        MapColor::Rgb {
            red: 25,
            green: 113,
            blue: 194,
        },
    ),
    (
        "Violet",
        MapColor::Rgb {
            red: 121,
            green: 80,
            blue: 242,
        },
    ),
];

#[component]
pub(crate) fn MapInspector(state: MapState) -> NodeId {
    let selected = create_memo(move || state.selected.get());

    view! {
        <List spacing=Space::Xl>
            <RegionInspector state={state} />
            <Show
                value={move || selected.with(Option::is_some)}
                fallback={move || view! {
                    <PointList state={state} />
                }}
            >
                <PointDetails state={state} selected={selected} />
            </Show>
        </List>
    }
}

#[component]
fn RegionInspector(state: MapState) -> NodeId {
    let region = state.preview_region;
    let fixed = create_memo(move || region.with(Option::is_some));
    view! {
        <Section title="Preview region">
            <Checkbox
                label="Show a fixed region"
                checked={Binding::new(fixed, move |on: bool| {
                    let region = on.then(|| state.visible_region());
                    state.record(Map::set_preview_region(region));
                })}
                @test_id={"map.preview-region"}
            />
            <Show
                value={fixed}
                fallback={move || view! {
                    <Text style=TextStyle::CAPTION>
                        "Previews show the whole world."
                    </Text>
                }}
            >
                <List spacing=Space::Lg>
                    <RegionEdges state={state} />
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=Space::Sm
                        wrap=true
                    >
                        <Button
                            label="Use current view"
                            @test_id={"map.capture-region"}
                            on_click={move || {
                                let region = Some(state.visible_region());
                                state.record(Map::set_preview_region(region));
                            }}
                        />
                        <Button
                            label="Zoom to region"
                            on_click={move || state.show_preview_region()}
                        />
                    </List>
                </List>
            </Show>
        </Section>
    }
}

#[component]
fn RegionEdges(state: MapState) -> NodeId {
    let edge = move |label: &'static str,
                     limit: f64,
                     read: fn(&MapRegionEdges) -> f64,
                     write: fn(&mut MapRegionEdges, f64)| {
        let value = create_memo(move || {
            state
                .preview_region
                .get()
                .map_or(0.0, |region| read(&MapRegionEdges::from(region)))
        });
        let set = move |next: f64| {
            let Some(region) = state.preview_region.get_untracked() else {
                return;
            };
            let mut edges = MapRegionEdges::from(region);
            write(&mut edges, next);
            state.record(Map::set_preview_region(Some(edges.into())));
        };
        view! {
            <Coordinate state label limit value={Binding::new(value, set)} />
        }
    };
    view! {
        <Form>||
            {edge("North", MAX_LATITUDE, |edges| edges.north, |edges, to| edges.north = to)}
            {edge("South", MAX_LATITUDE, |edges| edges.south, |edges, to| edges.south = to)}
            {edge("West", MAX_LONGITUDE, |edges| edges.west, |edges, to| edges.west = to)}
            {edge("East", MAX_LONGITUDE, |edges| edges.east, |edges, to| edges.east = to)}
        </Form>
    }
}

struct MapRegionEdges {
    north: f64,
    south: f64,
    west: f64,
    east: f64,
}

impl From<be_type_map::MapRegion> for MapRegionEdges {
    fn from(region: be_type_map::MapRegion) -> Self {
        Self {
            north: region.north,
            south: region.south,
            west: region.west,
            east: region.east,
        }
    }
}

impl From<MapRegionEdges> for be_type_map::MapRegion {
    fn from(edges: MapRegionEdges) -> Self {
        Self::new(edges.west, edges.south, edges.east, edges.north)
    }
}

/// A field of a `Form` for degrees, up to `limit` either way.
#[component]
fn Coordinate(
    state: MapState,
    label: &'static str,
    limit: f64,
    #[prop(required)] value: Binding<f64>,
) -> NodeId {
    view! {
        <Field label>
            <NumberInput
                value
                on_scrub={move |change| state.drag_value(change)}
                min={-limit}
                max={limit}
                label
            />
        </Field>
    }
}

#[component]
fn PointList(state: MapState) -> NodeId {
    let points = state.points;
    let ids = create_memo(move || {
        points
            .get()
            .iter()
            .map(|point| point.id)
            .collect::<Vec<Uuid>>()
    });
    let empty = create_memo(move || ids.with(Vec::is_empty));
    view! {
        <Section title="Points of interest">
            <Show
                value={empty}
                fallback={|| view! {
                    <Text style=TextStyle::CAPTION>"Select a marker to edit it."</Text>
                }}
            >
                <Text style=TextStyle::CAPTION>
                    "Add blocks with the + button, by dragging them in from Files, or by pasting an image."
                </Text>
            </Show>
            <List spacing=Space::None>
                <ForEach value={ids}>|id: Uuid|
                    <PointRow state id />
                </ForEach>
            </List>
        </Section>
    }
}

#[component]
fn PointRow(state: MapState, id: Uuid) -> NodeId {
    let theme = use_theme();
    let point = create_memo(move || state.points.get().into_iter().find(|point| point.id == id));
    let label = create_memo(move || point_name(&state, point.get()));
    let swatch = create_memo(move || {
        let color = point.get()?.color;
        Some(TextColor::Custom(theme.own_color(marker_color(color))))
    });
    let element_test_id = format!("map.point.{id}");
    view! {
        <ActionRow
            @test_id={element_test_id}
            label
            glyph=ICON_CIRCLE
            glyph_color={swatch}
            on_click={move || {
                state.select(Some(id));
                if let Some(point) = state.points.get_untracked().iter().find(|point| point.id == id) {
                    state.centre_on(point.position);
                }
            }}
        />
    }
}

#[component]
fn PointDetails(state: MapState, selected: Memo<Option<Uuid>>) -> NodeId {
    let point = create_memo(move || {
        let id = selected.get()?;
        state.points.get().into_iter().find(|point| point.id == id)
    });
    let label = create_memo(move || point_name(&state, point.get()));
    let block = create_memo(move || {
        let point = point.get()?;
        let label = state.label_of(point.block_id).ok()?;
        Some(ChildTarget::new(point.block_id, label.block_type))
    });
    let editor = state.editor();
    let latitude = create_memo(move || point.get().map_or(0.0, |point| point.position.latitude));
    let longitude = create_memo(move || point.get().map_or(0.0, |point| point.position.longitude));
    let custom = create_memo(move || {
        point
            .get()
            .map_or(Color32::TRANSPARENT, |point| marker_color(point.color))
    });

    view! {
        <List spacing=Space::Xl>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <BackButton
                    label="Back to all points"
                    @test_id={"map.point.back"}
                    on_click={move || state.select(None)}
                />
                <ListItem grow=1.0>
                    <Text style=TextStyle::HEADING overflow=Overflow::Ellipsis>{label}</Text>
                </ListItem>
            </List>
            <Frame height=PREVIEW_HEIGHT radius=Radius::Row>
                <ChildBlock
                    editor={editor}
                    block={block}
                    mode=ChildMode::Preview
                    on_state={move |_| {}}
                />
            </Frame>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Button
                    label="Edit"
                    disabled={move || block.with(Option::is_none)}
                    on_click={move || {
                        if let Some(target) = block.get_untracked() {
                            state.editor().open(OpenRequest::of(target.id, target.block_type));
                        }
                    }}
                />
                <Button
                    icon_only=true
                    glyph=ICON_LOCATE_FIXED
                    label="Centre the map here"
                    on_click={move || {
                        if let Some(point) = point.get_untracked() {
                            state.centre_on(point.position);
                        }
                    }}
                />
                <Button
                    icon_only=true
                    glyph=ICON_TRASH
                    label="Remove this point of interest"
                    @test_id={"map.point.remove"}
                    on_click={move || {
                        if let Some(point) = point.get_untracked() {
                            state.remove_point(point.id);
                        }
                    }}
                />
            </List>
            <Section title="Position">
                <Form>||
                    <Coordinate
                        state
                        label="Latitude"
                        limit=MAX_LATITUDE
                        value={Binding::new(latitude, move |value: f64| {
                            let Some(mut point) = point.get_untracked() else {
                                return;
                            };
                            point.position.latitude = value;
                            state.record(Map::update(&[point]));
                        })}
                    />
                    <Coordinate
                        state
                        label="Longitude"
                        limit=MAX_LONGITUDE
                        value={Binding::new(longitude, move |value: f64| {
                            let Some(mut point) = point.get_untracked() else {
                                return;
                            };
                            point.position.longitude = value;
                            state.record(Map::update(&[point]));
                        })}
                    />
                </Form>
            </Section>
            <Section title="Colour">
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                    <ForEach
                        value={COLOR_PRESETS.map(|(name, _)| name.to_owned()).to_vec()}
                    >|name: String|
                        <ColorPreset state point={point} name />
                    </ForEach>
                </List>
                <ColorInput
                    on_drag_change={move |change| state.drag_value(change)}
                    value={Binding::new(custom, move |color: Color32| {
                        let Some(mut point) = point.get_untracked() else {
                            return;
                        };
                        let [red, green, blue, _] = color.to_array();
                        point.color = MapColor::Rgb { red, green, blue };
                        state.record(Map::update(&[point]));
                    })}
                    label="Custom colour"
                />
            </Section>
        </List>
    }
}

#[component]
fn ColorPreset(state: MapState, point: Memo<Option<MapPoint>>, name: String) -> NodeId {
    let Some((_, color)) = COLOR_PRESETS.into_iter().find(|(label, _)| *label == name) else {
        unreachable!("the preset was named by the list it came from");
    };
    let chosen = create_memo(move || point.get().is_some_and(|point| point.color == color));
    view! {
        <SwatchButton
            color={marker_color(color)}
            label={name}
            selected={chosen}
            on_click={move || {
                let Some(mut chosen) = point.get_untracked() else {
                    return;
                };
                chosen.color = color;
                state.record(Map::update(&[chosen]));
            }}
        />
    }
}

fn point_name(state: &MapState, point: Option<MapPoint>) -> String {
    point.map_or_else(String::new, |point| state.name_of(point.block_id))
}
