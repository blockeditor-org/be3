mod surface;
#[cfg(test)]
mod tests;

use be_lib_stable_hash::HashSet;
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use be_sdk_api::SurfaceRect;
use be_sdk_api::accesskit::ActionRequest;
use be_sdk_api::{Stopped, TimedInput, ViewId, ViewRef, WindowRequest};

use crate::{Editor, Frame, ShownView, ViewHandler};
#[cfg(target_arch = "wasm32")]
use crate::{PaintTarget, SurfaceGpu};

pub use surface::{Damage, Surface, Surfaces};

pub trait Regions: 'static {
    type Painter: Default + 'static;

    fn input(
        &mut self,
        region: &ShownView,
        event: &TimedInput,
        over: Option<(ViewRef, be_lib_geometry::Pos2)>,
    );

    fn dismiss_anchored(&mut self, _region: &ShownView, _views: &[ViewId]) {}

    fn run_action(&mut self, _region: &ShownView, _id: &str) {}

    fn node_action(&mut self, _region: &ShownView, _request: ActionRequest) {}

    fn owner(&self, _view: ViewRef) -> Option<ViewRef> {
        None
    }

    /// `used` is the editor whose view last took input, or that of the first shown before any did.
    fn frame(
        &mut self,
        used: Option<Editor>,
        active: Option<ViewRef>,
        regions: &[ShownView],
    ) -> Result<Ran, Option<Stopped>>;

    fn opened(&mut self, _regions: &[ShownView]) {}

    fn framed(
        &mut self,
        surfaces: &mut Surfaces<Self::Painter>,
        region: &ShownView,
        keyboard: Option<ViewRef>,
    ) -> Frame;

    fn anchored_frame(&mut self, _region: &ShownView) -> Frame {
        Frame::default()
    }

    fn anchored(&mut self, _view: ViewRef) -> Option<&mut Surface<Self::Painter>> {
        None
    }

    fn painting(
        &mut self,
        _surfaces: &Surfaces<Self::Painter>,
        _region: ViewRef,
    ) -> Option<beui_paint_format::Painting> {
        None
    }

    fn overflows(&mut self, _region: ViewRef) -> Vec<String> {
        Vec::new()
    }

    #[cfg(target_arch = "wasm32")]
    fn paint(
        painter: &mut Self::Painter,
        gpu: &SurfaceGpu,
        target: &PaintTarget<'_>,
        size: (u32, u32),
        repaint: Damage,
    ) -> Option<Vec<SurfaceRect>>;
}

#[derive(Default)]
pub struct Ran {
    pub keyboard: Option<ViewRef>,
    pub asks: Vec<(ViewRef, WindowRequest)>,
    pub repaint_after: Option<Duration>,
    pub animating: bool,
    /// The frame has not yet taken in all the input it was sent
    /// (`present-commit.input-waiting`).
    pub input_waiting: bool,
}

pub struct Driver<R: Regions> {
    regions: R,
    /// The editor whose view last took input.
    used: Option<Editor>,
    surfaces: Surfaces<R::Painter>,
    active: Option<ViewRef>,
    #[cfg(target_arch = "wasm32")]
    gpu: Option<SurfaceGpu>,
}

impl<R: Regions> Driver<R> {
    pub fn new(regions: R) -> Self {
        Self {
            regions,
            used: None,
            surfaces: Surfaces::default(),
            active: None,
            #[cfg(target_arch = "wasm32")]
            gpu: None,
        }
    }

    pub fn of(handler: &mut dyn ViewHandler) -> Option<&mut Self> {
        (handler as &mut dyn std::any::Any).downcast_mut()
    }

    pub fn regions(&self) -> &R {
        &self.regions
    }

    pub fn regions_mut(&mut self) -> &mut R {
        &mut self.regions
    }

    pub fn surfaces(&self) -> &Surfaces<R::Painter> {
        &self.surfaces
    }

    fn finish(&mut self, id: ViewRef, mut frame: Frame) -> Frame {
        let surface = match self.regions.anchored(id) {
            Some(surface) => Some(surface),
            None => self.surfaces.get_mut(id),
        };
        if let Some(surface) = surface {
            frame.changed |= surface.unpainted();
            #[cfg(not(target_arch = "wasm32"))]
            surface.settle();
        }
        frame
    }
}

impl<R: Regions> ViewHandler for Driver<R> {
    fn input(
        &mut self,
        region: &ShownView,
        event: &TimedInput,
        over: Option<(ViewRef, be_lib_geometry::Pos2)>,
    ) {
        // What comes under a resting pointer is hovered, not used, and what is covered is left.
        let used = !matches!(
            event.input,
            be_sdk_api::Input::PointerRested(_) | be_sdk_api::Input::PointerLeft
        );
        if used {
            let id = region.id();
            self.active = Some(self.regions.owner(id).unwrap_or(id));
        }
        self.used = Some(region.editor);
        self.regions.input(region, event, over);
    }

    fn dismiss_anchored(&mut self, region: &ShownView, views: &[ViewId]) {
        self.used = Some(region.editor);
        self.regions.dismiss_anchored(region, views);
    }

    fn run_action(&mut self, region: &ShownView, id: &str) {
        self.regions.run_action(region, id);
    }

    fn node_action(&mut self, region: &ShownView, request: ActionRequest) {
        self.used = Some(region.editor);
        self.regions.node_action(region, request);
    }

    fn laid_out(&mut self, views: &[ViewRef]) {
        self.surfaces.retain(|id| views.contains(&id));
    }

    fn frame(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        let shown: HashSet<ViewRef> = regions.iter().map(ShownView::id).collect();
        self.surfaces.retain(|id| shown.contains(&id));
        for region in regions {
            self.surfaces.keep(region);
        }
        let first = regions.first().map(|region| region.editor);
        let used = self.used.or(first);
        let ran = match self.regions.frame(used, self.active, regions) {
            Ok(ran) => ran,
            Err(stopped) => {
                return regions
                    .iter()
                    .map(|_| Frame {
                        stopped: stopped.clone(),
                        ..Frame::default()
                    })
                    .collect();
            }
        };
        let keyboard = ran
            .keyboard
            .or(self.active)
            .filter(|id| shown.contains(id))
            .or_else(|| regions.first().map(ShownView::id));
        let fallback = regions.first().map(ShownView::id);
        // The app's one frame is asked for by a view something shows: a hidden editor's waits.
        let waits = regions
            .iter()
            .find(|region| !region.hidden)
            .map(ShownView::id)
            .or(fallback);
        let mut asks = ran.asks;
        regions
            .iter()
            .map(|region| {
                let id = region.id();
                let mut mine = Vec::new();
                asks.retain(|(from, ask)| {
                    let owner = regions
                        .iter()
                        .map(ShownView::id)
                        .find(|region| region.instance == from.instance)
                        .or(fallback);
                    let here = owner == Some(id);
                    if here {
                        mine.push(ask.clone());
                    }
                    !here
                });
                let frame = Frame {
                    repaint_after: ran.repaint_after.filter(|_| waits == Some(id)),
                    animating: ran.animating,
                    input_waiting: ran.input_waiting,
                    asks: mine,
                    ..self.regions.framed(&mut self.surfaces, region, keyboard)
                };
                self.finish(id, frame)
            })
            .collect()
    }

    fn frame_opened(&mut self, regions: &[ShownView]) -> Vec<Frame> {
        for region in regions.iter().filter(|region| !region.view.is_anchored()) {
            self.surfaces.keep(region);
        }
        self.regions.opened(regions);
        regions
            .iter()
            .map(|region| {
                let frame = match region.view.is_anchored() {
                    true => self.regions.anchored_frame(region),
                    false => self.regions.framed(&mut self.surfaces, region, None),
                };
                self.finish(region.id(), frame)
            })
            .collect()
    }

    fn painting(&mut self, region: ViewRef) -> Option<beui_paint_format::Painting> {
        self.regions.painting(&self.surfaces, region)
    }

    fn overflows(&mut self, region: ViewRef) -> Vec<String> {
        self.regions.overflows(region)
    }

    #[cfg(target_arch = "wasm32")]
    fn paint(&mut self, region: ViewRef, target: &PaintTarget<'_>) -> Option<Vec<SurfaceRect>> {
        if self.gpu.is_none() {
            self.gpu = crate::surface_gpu();
        }
        let surface = match self.regions.anchored(region) {
            Some(surface) => {
                surface.size = (target.width, target.height);
                surface
            }
            None => self.surfaces.get_mut(region)?,
        };
        surface.paint(target, |painter, target, size, repaint| {
            R::paint(painter, self.gpu.as_ref()?, target, size, repaint)
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn unrendered(&mut self, region: ViewRef) {
        let surface = match self.regions.anchored(region) {
            Some(surface) => Some(surface),
            None => self.surfaces.get_mut(region),
        };
        if let Some(surface) = surface {
            surface.settle();
        }
    }
}
