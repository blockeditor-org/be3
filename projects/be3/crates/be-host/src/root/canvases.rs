//! The canvases a root's frame shows in on the web (`page`): one for each layer of
//! the frame's layer list, in `#layers` above the host's canvas, placed by CSS
//! (`canvas_style`).

use be_lib_stable_hash::HashMap;

use be_lib_layers::{Layer, LayerId};
use wasm_bindgen::JsCast;

/// Where every canvas goes: `#layers`, above the host's canvas.
const LAYERS: &str = "layers";

/// Where a surface shows: a canvas for the layer `layer`, in `#layers` above the host's canvas,
/// styled by `style` (`canvas_style`).
pub struct CanvasPlacement<S> {
    pub layer: LayerId,
    pub surface: S,
    pub style: String,
}

/// Whoever draws into the canvases a set of `Canvases` shows: the root's page, which
/// draws the root's own surfaces, and its apps' workers.
pub trait DrawsCanvases {
    /// What a canvas shows, as its placements name it, and as its `data-surface` names it.
    type Surface: Copy + PartialEq + std::fmt::Debug;

    /// Has whoever draws `surface` draw it into `canvas`, the canvas `id`, just made: on the
    /// page, or handed to a worker (`offscreen`).
    fn show(
        &self,
        id: u32,
        canvas: &web_sys::HtmlCanvasElement,
        surface: Self::Surface,
    ) -> Result<(), String>;

    /// Has the canvas `id`, which showed `from`, show `to` instead, keeping what it shows until
    /// `to` is drawn into it: None where it cannot (`to` is drawn by someone else), so `to` shows
    /// in another canvas.
    fn retarget(
        &self,
        id: u32,
        from: Self::Surface,
        to: Self::Surface,
    ) -> Option<Result<(), String>>;

    /// Stops drawing into the canvas `id`, which showed `surface`.
    fn forget(&self, id: u32, surface: Self::Surface);

    /// Which kind of canvas shows `surface`, as its `data-kind` names it for whatever inspects
    /// the page (projects/be3/crates/be-host/web-test).
    fn kind(&self, surface: Self::Surface) -> &'static str;
}

/// The canvas `canvas` as whoever draws it off the page's thread draws into it: its control moves
/// there.
pub fn offscreen(canvas: &web_sys::HtmlCanvasElement) -> Result<web_sys::OffscreenCanvas, String> {
    canvas
        .transfer_control_to_offscreen()
        .map_err(|_| "a canvas could not be handed to whoever draws it".to_owned())
}

/// The CSS that places a screen's canvas for `layer`, at `scale` CSS pixels per point, `order`
/// its place among the canvases it stacks with. It never sizes the canvas: the element keeps its
/// natural size, which is the backing store its worker last showed, and the matrix maps one of
/// its pixels as the layer's transform does, with the layer's clip in its own pixels. So the
/// browser never scales a canvas into a box of another size, even when the worker shows a
/// texture of a new size before the host hears of it: until then that texture still shows at its
/// own size, from the same corner.
pub fn canvas_style(layer: &Layer, scale: f32, order: usize) -> Option<String> {
    let transform = layer.transform;
    let (per_x, per_y) = (transform.across() * scale, transform.down() * scale);
    let origin = transform.origin();
    if per_x.length() <= f32::EPSILON || per_y.length() <= f32::EPSILON {
        return None;
    }
    let radius = layer.corner_radius * scale / per_x.length();
    let [top_left, top_right, bottom_right, bottom_left] = layer
        .rounded()
        .map(|rounded| if rounded { radius } else { 0.0 });
    let clip = layer.clip;
    Some(format!(
        "transform:matrix({},{},{},{},{},{});\
         clip-path:xywh({}px {}px {}px {}px round {}px {}px {}px {}px);opacity:{};z-index:{order}",
        per_x.x,
        per_x.y,
        per_y.x,
        per_y.y,
        origin.x * scale,
        origin.y * scale,
        clip.min.x,
        clip.min.y,
        clip.width(),
        clip.height(),
        top_left,
        top_right,
        bottom_right,
        bottom_left,
        layer.opacity,
    ))
}

/// The CSS that places the element showing `layer`'s fill (`Layer::fill`) over its clip, at
/// `scale` CSS pixels per point, `order` its place among the elements it stacks with: placed by
/// the layer's transform as its canvas is (`canvas_style`), sized to the clip, which may reach
/// past what the canvas holds. None for a layer with no fill.
pub fn fill_style(layer: &Layer, scale: f32, order: usize) -> Option<String> {
    let [red, green, blue, alpha] = layer.fill?;
    let transform = layer.transform;
    let (per_x, per_y) = (transform.across() * scale, transform.down() * scale);
    let origin = transform.origin();
    let clip = layer.clip;
    if per_x.length() <= f32::EPSILON || per_y.length() <= f32::EPSILON || !clip.is_positive() {
        return None;
    }
    Some(format!(
        "position:absolute;left:0;top:0;transform-origin:0 0;pointer-events:none;\
         transform:matrix({},{},{},{},{},{}) translate({}px,{}px);\
         width:{}px;height:{}px;background:rgba({red},{green},{blue},{});opacity:{};z-index:{order}",
        per_x.x,
        per_x.y,
        per_y.x,
        per_y.y,
        origin.x * scale,
        origin.y * scale,
        clip.min.x,
        clip.min.y,
        clip.width(),
        clip.height(),
        f32::from(alpha) / 255.0,
        layer.opacity,
    ))
}

/// The elements showing the fills of the frame's layers (`fill_style`), in `#layers` under
/// their canvases, by layer.
#[derive(Default)]
pub struct Fills {
    shown: HashMap<LayerId, (web_sys::Element, String)>,
}

impl Fills {
    /// Shows a fill for each of `fills`, by layer and its style, and takes the rest off the
    /// page.
    pub fn place(&mut self, fills: Vec<(LayerId, String)>) -> Result<(), String> {
        let mut shown = HashMap::default();
        for (layer, style) in fills {
            let (element, was) = match self.shown.remove(&layer) {
                Some(held) => held,
                None => {
                    let element = web_sys::window()
                        .and_then(|window| window.document())
                        .ok_or("the page has no document")?
                        .create_element("div")
                        .map_err(|_| "a fill could not be made".to_owned())?;
                    let _ = element.set_attribute("data-kind", "fill");
                    self::layer()?
                        .append_child(&element)
                        .map_err(|_| "a fill could not be shown".to_owned())?;
                    (element, String::new())
                }
            };
            if was != style {
                let _ = element.set_attribute("style", &style);
            }
            shown.insert(layer, (element, style));
        }
        self.clear();
        self.shown = shown;
        Ok(())
    }

    /// Takes every fill off the page.
    pub fn clear(&mut self) {
        for (_, (element, _)) in self.shown.drain() {
            element.remove();
        }
    }
}

struct Shown<S> {
    id: u32,
    element: web_sys::HtmlCanvasElement,
    surface: S,
    style: String,
}

/// The canvases the root's frame shows in, on the root's page. A canvas keeps
/// what was last drawn into it, so a canvas whose layer leaves the list moves to a new layer
/// showing the same surface (a view mounted anew), and one whose surface is still retained (a
/// surface its app has not let go of) stays on the page, hidden, until a layer shows that surface
/// again or it is let go, as natively the presenter keeps its texture: shown again, a view shows
/// its last frame at once rather than an empty canvas until its drawer paints it
/// (projects/be3/guides/apps/runtime.md, Layout and present commits).
pub struct Canvases<S> {
    shown: HashMap<LayerId, Shown<S>>,
    hidden: Vec<Shown<S>>,
}

impl<S> Default for Canvases<S> {
    fn default() -> Self {
        Self {
            shown: HashMap::default(),
            hidden: Vec::new(),
        }
    }
}

/// The style of a canvas kept while its view is hidden.
const HIDDEN: &str = "display: none";

impl<S: Copy + PartialEq + std::fmt::Debug> Canvases<S> {
    /// Shows each of `placements` in a canvas, keeping hidden the canvases of the surfaces
    /// `retained` holds that no placement shows. A layer that shows another surface than it did
    /// keeps its canvas, which shows what it did until the new surface is drawn into it (a view
    /// shown again on a surface of its own), where its drawer can (`retarget`). Answers the
    /// surfaces that could not be shown, and why.
    pub fn place<D: DrawsCanvases<Surface = S>>(
        &mut self,
        drawer: &D,
        placements: Vec<CanvasPlacement<S>>,
        retained: impl Fn(S) -> bool,
    ) -> Vec<(S, String)> {
        let mut placed = HashMap::with_capacity_and_hasher(placements.len(), Default::default());
        let mut failed = Vec::new();
        let mut unplaced = Vec::new();
        for placement in placements {
            match self.shown.remove(&placement.layer) {
                Some(shown) if shown.surface == placement.surface => {
                    let key = placement.layer;
                    placed.insert(key, update(shown, placement));
                }
                Some(mut shown) => {
                    match drawer.retarget(shown.id, shown.surface, placement.surface) {
                        Some(retargeted) => {
                            if let Err(error) = retargeted {
                                failed.push((placement.surface, error));
                            }
                            trace(
                                &shown.element,
                                "retargeted",
                                &format!(
                                    "layer {:?} from {:?}; hidden then: {:?}",
                                    placement.layer,
                                    shown.surface,
                                    self.hidden
                                        .iter()
                                        .map(|hidden| hidden.surface)
                                        .collect::<Vec<_>>()
                                ),
                            );
                            log(&format!(
                                "retargeted layer {:?} from {:?} (retained: {}) to {:?}",
                                placement.layer,
                                shown.surface,
                                retained(shown.surface),
                                placement.surface
                            ));
                            shown.surface = placement.surface;
                            trace(&shown.element, "surface", &format!("{:?}", shown.surface));
                            let key = placement.layer;
                            placed.insert(key, update(shown, placement));
                        }
                        None => {
                            self.hidden.push(shown);
                            unplaced.push(placement);
                        }
                    }
                }
                None => unplaced.push(placement),
            }
        }
        let mut left: Vec<Shown<S>> = self.shown.drain().map(|(_, shown)| shown).collect();
        left.append(&mut self.hidden);
        for placement in unplaced {
            let reused = left
                .iter()
                .position(|shown| shown.surface == placement.surface)
                .map(|at| left.swap_remove(at));
            let shown = match reused {
                Some(shown) => {
                    log(&format!(
                        "reused {:?} for layer {:?}",
                        shown.surface, placement.layer
                    ));
                    shown
                }
                None => match create(drawer, placement.surface) {
                    Ok(shown) => {
                        log(&format!(
                            "made {:?} for layer {:?}",
                            placement.surface, placement.layer
                        ));
                        trace(
                            &shown.element,
                            "made",
                            &format!(
                                "layer {:?}; no canvas showed it, of {:?}",
                                placement.layer,
                                left.iter().map(|left| left.surface).collect::<Vec<_>>()
                            ),
                        );
                        shown
                    }
                    Err(error) => {
                        failed.push((placement.surface, error));
                        continue;
                    }
                },
            };
            let key = placement.layer;
            placed.insert(key, update(shown, placement));
        }
        for mut shown in left {
            let hides = retained(shown.surface)
                && !self
                    .hidden
                    .iter()
                    .any(|hidden| hidden.surface == shown.surface);
            if !hides {
                log(&format!(
                    "removed {:?} (retained: {})",
                    shown.surface,
                    retained(shown.surface)
                ));
                shown.element.remove();
                drawer.forget(shown.id, shown.surface);
                continue;
            }
            if shown.style != HIDDEN {
                log(&format!("hid {:?}", shown.surface));
                let _ = shown.element.set_attribute("style", HIDDEN);
                shown.style = HIDDEN.to_owned();
            }
            self.hidden.push(shown);
        }
        self.shown = placed;
        failed
    }

    /// Has a hidden canvas for each of `surfaces` that none shows or keeps, so that what is drawn
    /// before a layer shows it is there once one does.
    pub fn keep<D: DrawsCanvases<Surface = S>>(&mut self, drawer: &D, surfaces: &[S]) {
        for &surface in surfaces {
            let mut held = self.shown.values().chain(&self.hidden);
            if held.any(|held| held.surface == surface) {
                continue;
            }
            // An app that stopped draws nothing to keep.
            let Ok(mut kept) = create(drawer, surface) else {
                continue;
            };
            log(&format!("made {surface:?}, hidden"));
            let _ = kept.element.set_attribute("style", HIDDEN);
            kept.style = HIDDEN.to_owned();
            self.hidden.push(kept);
        }
    }

    /// Takes every canvas off the page, and `drawer`, if any is left, forgets each.
    pub fn clear<D: DrawsCanvases<Surface = S>>(&mut self, drawer: Option<&D>) {
        let shown = self.shown.drain().map(|(_, shown)| shown);
        for shown in shown.chain(self.hidden.drain(..)) {
            shown.element.remove();
            if let Some(drawer) = drawer {
                drawer.forget(shown.id, shown.surface);
            }
        }
    }
}

/// Moves `shown` to `placement`: its style.
fn update<S: Copy>(mut shown: Shown<S>, placement: CanvasPlacement<S>) -> Shown<S> {
    if shown.style != placement.style {
        let _ = shown.element.set_attribute("style", &placement.style);
        shown.style = placement.style;
    }
    shown
}

fn create<D: DrawsCanvases>(drawer: &D, surface: D::Surface) -> Result<Shown<D::Surface>, String> {
    thread_local! {
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    let failed = |_| "a canvas could not be made".to_owned();
    let layer = layer()?;
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("the page has no document")?;
    let element: web_sys::HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(failed)?
        .dyn_into()
        .map_err(|_| "a canvas could not be made".to_owned())?;
    let _ = element.set_attribute("data-kind", drawer.kind(surface));
    trace(&element, "surface", &format!("{surface:?}"));
    layer.append_child(&element).map_err(failed)?;
    let id = NEXT.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    let shown = Shown {
        id,
        element,
        surface,
        style: String::new(),
    };
    match drawer.show(id, &shown.element, surface) {
        Ok(()) => Ok(shown),
        Err(error) => {
            shown.element.remove();
            Err(error)
        }
    }
}

/// Says on the page's console what happened to a canvas, which a page test prints: made,
/// reused, retargeted, hidden or removed, with the surface it showed.
fn log(what: &str) {
    web_sys::console::debug_1(&format!("canvas: {what}").into());
}

/// Notes on `element` as `data-NAME` what happened to the canvas, which a page test that finds
/// a canvas it did not expect prints (projects/be3/crates/be-host/web-test).
fn trace(element: &web_sys::HtmlCanvasElement, name: &str, what: &str) {
    let _ = element.set_attribute(&format!("data-{name}"), what);
}

fn layer() -> Result<web_sys::HtmlElement, String> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(LAYERS))
        .and_then(|layer| layer.dyn_into().ok())
        .ok_or_else(|| format!("the page has no #{LAYERS} element for apps to show in"))
}
