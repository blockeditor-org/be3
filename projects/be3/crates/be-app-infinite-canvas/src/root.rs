use be_type_infinite_canvas::{
    Canvas, CanvasContent, CanvasEntity, CanvasPoint, CanvasProfile, DEFAULT_RASTER_SIZE,
};

use be_sdk_beui::Loaded;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::Vec2;
use be_sdk_beui::beui::dock::{DockAlign, DockBarPlacement, DockEdge};
use be_sdk_beui::beui::dock::{
    DockBar, DockPane, DockSplit, DockTab, Docking, DockingLayout, SplitSize,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{Creation, Editor, EditorExt, LiveExt, PeopleBar, ZoomBar, no_picture_while};
use uuid::Uuid;

pub(crate) mod actions;
mod arrival;
pub(crate) mod canvas;
pub(crate) mod carry;
pub(crate) mod components;
pub(crate) mod entities;
pub(crate) mod export;
pub(crate) mod grid;
pub(crate) mod input;
pub(crate) mod layers;
pub(crate) mod menu;
pub(crate) mod mode;
pub(crate) mod overlay;
pub(crate) mod paint;
pub(crate) mod raster;
pub(crate) mod selection_bar;
pub(crate) mod sidebar;
pub(crate) mod sketch;
pub(crate) mod stand_in;
pub(crate) mod state;
pub(crate) mod style;
pub(crate) mod text;
pub(crate) mod toolbar;
pub(crate) mod touch;

use actions::canvas_actions;
use canvas::CanvasStage;
use layers::CanvasLayers;
use mode::{MODE, ModeBar};
use raster::RasterDialogs;
use sidebar::CanvasInspector;
use state::CanvasState;
use toolbar::{STAGE, SelectionDock, TOOLS, ToolBar, ZOOM};
use touch::TouchSetting;

use crate::geometry::MIN_SIZE;
use beui::Direction;

pub(crate) const INSPECTOR: &str = "inspector";
/// Room for its longest row of buttons within its pane.
const INSPECTOR_WIDTH: f32 = 280.0 + 2.0 * beui::dock::styled::PLATE_EDGE.px();
const LAYERS_HEIGHT: f32 = 240.0;

pub struct CanvasRoot;

#[component]
impl be_sdk_beui::BeuiRoot for CanvasRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let presented = editor.presenting().signal();
        view! {
            <Root>
                <Loaded>
                    <Show
                        value={presented}
                        fallback={move || view! {
                            <CanvasEditor editor={editor} />
                        }}
                    >
                        <CanvasPresented editor={editor} />
                    </Show>
                </Loaded>
            </Root>
        }
    }

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <Loaded>
                <CanvasPreview editor={editor} />
            </Loaded>
        }
    }

    async fn create_block(creation: Creation) -> Result<Uuid, String> {
        let (profile, layer) = match creation.template() {
            "vector" => (CanvasProfile::Vector, None),
            "raster" => (
                CanvasProfile::Raster,
                Some(CanvasEntity::raster(
                    CanvasPoint::default(),
                    DEFAULT_RASTER_SIZE,
                    DEFAULT_RASTER_SIZE,
                )),
            ),
            _ => (CanvasProfile::Prototyping, None),
        };
        let canvas = Canvas {
            profile,
            ..Canvas::with_entities(layer)
        };
        Ok(creation.create(&CanvasContent::new(&canvas)))
    }

    fn exporters() -> Vec<be_sdk_beui::Exporter> {
        vec![export::png_exporter().into(), export::svg_exporter().into()]
    }
}

#[component]
fn CanvasEditor(editor: Editor) -> NodeId {
    let state = CanvasState::new(editor, false);
    state.watch();

    report_intrinsic_size(editor, state);

    let content = NodeRef::new();
    editor.frame(&content);
    let scope = NodeRef::new();
    action_scope(&scope);
    let actions = canvas_actions(state);
    // With the frame's fit once it has zoom actions, whenever it makes them.
    let zoom = editor.zoom_actions();
    let menu_actions = actions.clone();
    create_effect(move || {
        let fit_all = zoom.get().map(|zoom| zoom.fit);
        add_to_menu(menu::frame_menu(&menu_actions, state, fit_all.as_ref()));
    });
    let touch = actions.touch;
    provide_context(actions);
    let bar_size = create_signal(Vec2::ZERO);
    let layout = DockingLayout::<&'static str>::new();
    view! {
        <Docking layout>
            <DockSplit size={SplitSize::Second(INSPECTOR_WIDTH)}>
                <DockPane stage=true>
                    <DockTab id=STAGE>
                        <Layers @node_ref=&scope>
                            <TouchSetting editor choice={touch} />
                            <RasterDialogs state />
                            <CanvasStage @node_ref={&content} state={state} />
                            <SelectionDock state layout bar={bar_size.read_only()} />
                        </Layers>
                    </DockTab>
                </DockPane>
                <Show
                    value={move || {
                        state.profile.get() != CanvasProfile::Prototyping
                    }}
                >
                    <DockSplit
                        direction=Direction::Vertical
                        size={SplitSize::Second(LAYERS_HEIGHT)}
                    >
                        <DockPane id="inspector">
                            <DockTab id=INSPECTOR title="Inspector">
                                <CanvasInspector state={state} />
                            </DockTab>
                        </DockPane>
                        <DockPane>
                            <DockTab title="Layers" bare=true>
                                <CanvasLayers state={state} />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </Show>
            </DockSplit>
            <DockBar
                id=MODE
                parent=STAGE
                title="Mode"
                starts_shown=false
                placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::Start)}
            >
                <ModeBar />
            </DockBar>
            <DockBar
                id=TOOLS
                parent=STAGE
                title="Tools"
                placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
            >
                <ToolBar state size={bar_size} />
            </DockBar>
            <DockBar
                id=ZOOM
                parent=STAGE
                title="Zoom"
                placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::End)}
            >
                <ZoomBar editor />
            </DockBar>
            <PeopleBar
                editor
                parent=STAGE
                placement={DockBarPlacement::Over(DockEdge::Right, DockAlign::Center)}
                placed={state.placed()}
                go={move |client: u64| state.go_to(client)}
            />
        </Docking>
    }
}

#[component]
fn CanvasPresented(editor: Editor) -> NodeId {
    let state = CanvasState::new(editor, true);
    state.watch();
    // Its placer fits it to its place by its size, as it fits the canvas it edits.
    report_intrinsic_size(editor, state);
    let content = NodeRef::new();
    editor.frame(&content);
    provide_context(canvas_actions(state));
    view! {
        <CanvasStage @node_ref=&content state={state} />
    }
}

#[component]
fn CanvasPreview(editor: Editor) -> NodeId {
    let state = CanvasState::new(editor, true);
    state.watch();
    report_intrinsic_size(editor, state);
    provide_context(canvas_actions(state));
    let drawn = state.entities.ids();
    no_picture_while(move || drawn.with(Vec::is_empty));
    view! {
        <CanvasStage state={state} />
    }
}

/// Tells the size of what the canvas holds, which a placer fits its card to and zooms its
/// camera over.
fn report_intrinsic_size(editor: Editor, state: CanvasState) {
    create_effect(move || {
        let size = state.region.get().size();
        editor.set_intrinsic_size(Vec2::new(size.x.max(MIN_SIZE), size.y.max(MIN_SIZE)));
    });
}
