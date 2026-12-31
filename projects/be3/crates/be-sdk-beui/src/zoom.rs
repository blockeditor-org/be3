//! The zoom of an editor that pans and zooms, by a camera of its own (`EditorExt::camera`) or the
//! host's (`capabilities.pan_and_zoom`): the frame registers `editor.zoom-in`, `editor.zoom-out`, `editor.zoom-reset` and `editor.zoom-fit` for it, by one
//! step (`beui::styled::ZOOM_STEP`), and `ZoomBar` shows them. "Fit" fits what the editor
//! keeps fitted (`EditorExt::keep_fitted`), or what it says fitting means (`EditorExt::fit_with`).

use crate::LiveExt;
use std::rc::Rc;

use be_block_content::ViewStateKind;
use be_wasm_schema::Schema;
use beui::NodeId;
use beui::canvas::{Camera, PanZoomView};
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::icons::{ICON_SCAN, ICON_ZOOM_IN, ICON_ZOOM_OUT};
use beui::reactive::*;
use beui::styled::ZOOM_STEP;
use beui::styled::*;
use uuid::Uuid;

use crate::chrome::narrow_chrome;
use crate::editor::state;
use crate::toolkit::Toolkit;
use crate::{Editor, EditorExt};

/// The frame's zoom actions for one editor.
#[derive(Clone)]
pub struct ZoomActions {
    pub zoom_in: Action,
    pub zoom_out: Action,
    pub reset: Action,
    pub fit: Action,
    /// Whether the editor has a fit (`keep_fitted`, `fit_with`), which `fit` runs.
    pub fits: Memo<bool>,
    /// Of 100%.
    pub scale: Memo<f32>,
}

impl PartialEq for ZoomActions {
    fn eq(&self, other: &Self) -> bool {
        self.zoom_in.key() == other.zoom_in.key()
    }
}

/// What "fit" does for an editor.
#[derive(Clone)]
pub(crate) struct Fitter(pub(crate) Rc<dyn Fn()>);

impl PartialEq for Fitter {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What the zoom actions move: the host's camera, or one of the editor's own (`EditorExt::camera`).
#[derive(Clone, Copy)]
enum Zoomed {
    Host(Editor),
    Own(Camera),
}

impl Zoomed {
    fn zoom(self, factor: f32) {
        match self {
            Zoomed::Host(editor) => editor.zoom(factor),
            Zoomed::Own(camera) => camera.zoom(factor),
        }
    }

    fn reset(self) {
        match self {
            Zoomed::Host(editor) => editor.zoom_to(1.0),
            Zoomed::Own(camera) => camera.zoom_to(1.0),
        }
    }

    fn scale(self) -> Memo<f32> {
        match self {
            Zoomed::Host(editor) => editor.scale().signal(),
            Zoomed::Own(camera) => camera.zoomed(),
        }
    }
}

/// Registers the zoom actions of `editor` while `live`: for the host's camera, or for one of its own
/// while it has one.
pub(crate) fn register(editor: Editor, live: Memo<bool>) {
    if Toolkit::of(editor).capabilities().pan_and_zoom {
        actions(editor, Zoomed::Host(editor), live);
    }
    let own = state(editor).camera;
    create_effect(move || {
        if let Some(camera) = own.get() {
            untrack(|| actions(editor, Zoomed::Own(camera), live));
        }
    });
}

fn actions(editor: Editor, zoomed: Zoomed, live: Memo<bool>) {
    let state = state(editor);
    let fit = state.fit;
    let fits = create_memo(move || fit.with(Option::is_some));
    state.zoom.set(Some(ZoomActions {
        zoom_in: Action::new("editor.zoom-in", "Zoom in", move || zoomed.zoom(ZOOM_STEP))
            .glyph(ICON_ZOOM_IN)
            .enabled(live)
            .register(),
        zoom_out: Action::new("editor.zoom-out", "Zoom out", move || {
            zoomed.zoom(ZOOM_STEP.recip())
        })
        .glyph(ICON_ZOOM_OUT)
        .enabled(live)
        .register(),
        reset: Action::new("editor.zoom-reset", "Zoom to 100%", move || zoomed.reset())
            .enabled(live)
            .register(),
        fit: Action::new("editor.zoom-fit", "Fit", move || {
            if let Some(Fitter(fit)) = fit.get_untracked() {
                fit();
            }
        })
        .glyph(ICON_SCAN)
        .enabled(create_memo(move || live.get() && fits.get()))
        .register(),
        fits,
        scale: zoomed.scale(),
    }));
}

/// Where an editor's own camera was moved to, by the view block of the tab it is in: so of a person
/// on a device, and no other tab's. None while it follows its fit.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
struct Looked {
    x: f64,
    y: f64,
    scale: f32,
}

impl ViewStateKind for Looked {
    const ID: Uuid = Uuid::from_u128(0xe94d_2ac9_61c8_4d0f_9ab6_27d6_4b0c_1f35);
}

/// Has the frame's zoom actions move `camera`, and keeps where it looks with the tab.
pub(crate) fn camera(editor: Editor, camera: Camera) -> Camera {
    let state = state(editor);
    state.camera.set(Some(camera));
    state.fit.set(Some(Fitter(Rc::new(move || camera.fit()))));
    on_cleanup(move || {
        if state.camera.is_alive() {
            state.camera.set(None);
        }
    });
    editor.view_state::<Looked>().keep(
        move |looked| {
            if let Some(Looked { x, y, scale }) = looked {
                camera.keep(Some(PanZoomView {
                    center: [x, y],
                    scale,
                }));
            }
        },
        move || {
            let PanZoomView {
                center: [x, y],
                scale,
            } = camera.kept().get()?;
            Some(Looked { x, y, scale })
        },
    );
    camera
}

/// The widest zoom the bar shows, up to 3200%: 4 is the font's widest digit.
const WIDEST: &str = "2444%";
/// The widest it keeps room for where there is little.
const WIDEST_NARROW: &str = "444%";

/// The frame's zoom actions as a bar: out, the zoom (which resets it to 100%), in, and fit
/// where the editor has one. Empty for an editor that is not pan-and-zoom.
#[component]
pub fn ZoomBar(editor: Editor) -> NodeId {
    let actions = editor.zoom_actions();
    let narrow = narrow_chrome();
    let widest = create_memo(move || match narrow.get() {
        true => WIDEST_NARROW.to_owned(),
        false => WIDEST.to_owned(),
    });
    view! {
        <Frame>
            <Show
                value={actions}
                fallback={|| view! {
                    <Frame />
                }}
            >|zoom: ReadSignal<ZoomActions>| {
                let zoom = zoom.get_untracked();
                let reset = zoom.reset.clone();
                let readout = create_memo(move || format!("{:.0}%", zoom.scale.get() * 100.0));
                view! {
                    <DockBarSurface label="Zoom" @test_id={"editor.zoom_bar"}>||
                        <Frame @test_id={"editor.zoom_bar.grip"}>
                            <DockBarGrip />
                        </Frame>
                        <Button
                            icon_only=true
                            action={zoom.zoom_out.clone()}
                            @test_id={"editor.zoom_out"}
                        />
                        <Button
                            label={readout}
                            widest
                            on_click={move || {
                                reset.run();
                            }}
                            @test_id={"editor.zoom"}
                        />
                        <Button
                            icon_only=true
                            action={zoom.zoom_in.clone()}
                            @test_id={"editor.zoom_in"}
                        />
                        <Show value={zoom.fits}>
                            <Button
                                icon_only=true
                                action={zoom.fit.clone()}
                                @test_id={"editor.zoom_fit"}
                            />
                        </Show>
                    </DockBarSurface>
                }
            }</Show>
        </Frame>
    }
}
