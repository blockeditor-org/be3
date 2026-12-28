//! Responsive design mode's toolbar and room. The simulated screen itself is
//! `beui_core::screen_simulation`, kept in the `Context`, so it stays simulated
//! after the inspector closes. Every mapping is a pure scale, which a program that
//! places surfaces outside `Document::show` relies on (`Context::simulation().screen_scale()`).

use beui_components_styled::*;
use beui_components_unstyled::ChoiceItem;
use beui_core::current::enter;
use beui_core::document::Document;
use beui_core::icons::{ICON_ROTATE_CW_SQUARE, ICON_X};
use beui_core::screen_simulation::{MAXIMUM_SIZE, MINIMUM_SIZE, ScreenSimulation};
use beui_types::NodeId;
use beui_types::{Vec2, vec2};
use beui_view::reactive::*;
use beui_view::types::{Align, Align2};

use super::State;

const PADDING: Space = Space::Md;
/// With the separator below it. A finger's bar, which is higher, fits in it too.
pub const HEIGHT: f32 = BAR_HEIGHT.px() + Stroke::Hairline.px();
const BAR_HEIGHT: Size = Size::Custom(Size::Control.px() + 2.0 * PADDING.px());
const SPACING: Space = Space::Sm;
const DEVICE_WIDTH: Size = Size::Custom(140.0);
const DIMENSION_WIDTH: Size = Size::Custom(72.0);
const ZOOM_WIDTH: Size = Size::Custom(84.0);

pub const DEVICES: [(&str, Vec2); 9] = [
    ("Responsive", Vec2::ZERO),
    ("iPhone SE", Vec2::new(375.0, 667.0)),
    ("iPhone 14", Vec2::new(390.0, 844.0)),
    ("Pixel 8", Vec2::new(412.0, 915.0)),
    ("Galaxy S24", Vec2::new(360.0, 780.0)),
    ("iPad Mini", Vec2::new(744.0, 1133.0)),
    ("iPad Pro", Vec2::new(1024.0, 1366.0)),
    ("Laptop", Vec2::new(1280.0, 800.0)),
    ("Desktop", Vec2::new(1920.0, 1080.0)),
];
pub const ZOOMS: [(&str, Option<f32>); 6] = [
    ("Fit", None),
    ("50%", Some(0.5)),
    ("75%", Some(0.75)),
    ("100%", Some(1.0)),
    ("150%", Some(1.5)),
    ("200%", Some(2.0)),
];
pub const DEFAULT: ScreenSimulation = ScreenSimulation {
    size: DEVICES[2].1,
    zoom: None,
};

pub struct Toolbar {
    pub document: Document,
    pub screen: Signal<ScreenSimulation>,
    device: NodeRef,
    zoom: NodeRef,
    _scope: Scope,
}

impl Toolbar {
    pub fn open(&self) -> bool {
        let device = self
            .device
            .try_get()
            .is_some_and(|select| self.document.api::<SelectApi<&'static str>>(select).open());
        let zoom = self
            .zoom
            .try_get()
            .is_some_and(|select| self.document.api::<SelectApi<Option<f32>>>(select).open());
        device || zoom
    }
}

pub fn build(state: Stored<State>) -> Toolbar {
    let owner = RootScope::new();
    let screen = create_signal(state.value().screen_simulation.get().unwrap_or(DEFAULT));
    let (device, zoom) = (NodeRef::new(), NodeRef::new());
    let mut document = Document::new();
    let root = enter(&mut document, move || {
        provide_context(ThemeStore::new(ThemeTokens::literal(&Theme::DARK)));
        view! {
            <ResponsiveToolbar state screen={screen.read_only()} device zoom />
        }
    });
    document.set_root(root);
    Toolbar {
        document,
        screen,
        device,
        zoom,
        _scope: owner.into_scope(),
    }
}

/// The name of the device `size` is, either way round, or "Responsive".
fn device_of(size: Vec2) -> &'static str {
    DEVICES
        .iter()
        .skip(1)
        .find(|(_, device)| *device == size || *device == vec2(size.y, size.x))
        .map_or(DEVICES[0].0, |(name, _)| *name)
}

fn zoom_of(label: &str) -> Option<f32> {
    ZOOMS
        .iter()
        .find(|(candidate, _)| *candidate == label)
        .map(|(_, zoom)| *zoom)
        .expect("a label from ZOOMS")
}

fn labels<T>(options: &[(&'static str, T)]) -> Vec<&'static str> {
    options.iter().map(|(label, _)| *label).collect()
}

#[component]
fn ResponsiveToolbar(
    state: Stored<State>,
    screen: ReadSignal<ScreenSimulation>,
    device: NodeRef,
    zoom: NodeRef,
) -> NodeId {
    let selected_device = create_memo(move || Some(device_of(screen.get().size)));
    let width = create_memo(move || f64::from(screen.get().size.x));
    let height = create_memo(move || f64::from(screen.get().size.y));
    let selected_zoom = create_memo(move || Some(screen.get().zoom));
    view! {
        <List spacing=Space::None>
            <Frame
                fill=ColorRole::Surface
                height=BAR_HEIGHT
                padding={Padding::horizontal(PADDING)}
                align={Align2::new(Align::Stretch, Align::Center)}
            >
                <Toolbar label="Device" spacing=SPACING>||
                    <Frame width=DEVICE_WIDTH>
                        <Select
                            @node_ref=&device
                            @test_id={"inspector.responsive.device"}
                            options={view! {
                                <ForEach value={labels(&DEVICES)}>|label: &'static str|
                                    <ChoiceItem value=label label />
                                </ForEach>
                            }}
                            selected={Binding::new(selected_device, move |name: Option<&'static str>| {
                                if let Some((_, size)) = DEVICES.iter().find(|(candidate, _)| Some(*candidate) == name)
                                    && *size != Vec2::ZERO
                                {
                                    state.value().update_screen(|screen| screen.resized(*size));
                                }
                            })}
                            label="Device"
                        />
                    </Frame>
                    <Frame width=DIMENSION_WIDTH>
                        <NumberInput
                            @test_id={"inspector.responsive.width"}
                            value={Binding::new(width, move |width: f64| {
                                state.value().update_screen(|screen| {
                                    screen.resized(vec2(width as f32, screen.size.y))
                                });
                            })}
                            min={f64::from(MINIMUM_SIZE)}
                            max={f64::from(MAXIMUM_SIZE)}
                            label="Width"
                        />
                    </Frame>
                    <Text style=TextStyle::CAPTION>"x"</Text>
                    <Frame width=DIMENSION_WIDTH>
                        <NumberInput
                            @test_id={"inspector.responsive.height"}
                            value={Binding::new(height, move |height: f64| {
                                state.value().update_screen(|screen| {
                                    screen.resized(vec2(screen.size.x, height as f32))
                                });
                            })}
                            min={f64::from(MINIMUM_SIZE)}
                            max={f64::from(MAXIMUM_SIZE)}
                            label="Height"
                        />
                    </Frame>
                    <Button
                        icon_only=true
                        @test_id={"inspector.responsive.rotate"}
                        glyph=ICON_ROTATE_CW_SQUARE
                        label="Rotate"
                        on_click={move || state.value().update_screen(ScreenSimulation::rotated)}
                    />
                    <Frame width=ZOOM_WIDTH>
                        <Select
                            @node_ref=&zoom
                            @test_id={"inspector.responsive.zoom"}
                            options={view! {
                                <ForEach value={labels(&ZOOMS)}>|label: &'static str|
                                    <ChoiceItem value={zoom_of(label)} label />
                                </ForEach>
                            }}
                            selected={Binding::new(selected_zoom, move |zoom: Option<Option<f32>>| {
                                if let Some(zoom) = zoom {
                                    state.value().update_screen(|screen| ScreenSimulation {
                                        zoom,
                                        ..screen
                                    });
                                }
                            })}
                            label="Zoom"
                        />
                    </Frame>
                    <Spacer />
                    <Button
                        icon_only=true
                        @test_id={"inspector.responsive.close"}
                        glyph=ICON_X
                        label="Close responsive design mode"
                        on_click={move || state.value().simulate_screen(None)}
                    />
                </Toolbar>
            </Frame>
            <Separator />
        </List>
    }
}
