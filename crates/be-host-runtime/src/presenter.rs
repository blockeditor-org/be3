use std::cell::RefCell;

use be_sdk_api::{ScreenId, ScreenLayout, ScreenPlacement};
use beui::native::painting::Painting;


use super::backend::{Availability, Frame};

#[cfg(not(target_arch = "wasm32"))]
use super::surface::{Presenter as PlatformPresenter, presenter as build_presenter};
#[cfg(target_arch = "wasm32")]
use super::web::presenter::{Presenter as PlatformPresenter, presenter as build_presenter};

pub(super) trait SurfacePresenter {
    type Frame;

    fn retain(&mut self, slot: u32, surfaces: &[u32]);

    fn release(&mut self, slot: u32);
}

const MAX_PENDING_FRAMES: usize = 8;

#[derive(Default)]
pub(super) struct Shared {
    pub(super) layout: ScreenLayout,
    /// The last frames the runtime keeps of views the app's layout left out (`be_sdk_app_host::holds::Shown`).
    pub(super) kept: Vec<ScreenPlacement>,
    pub(super) frames: Vec<Frame>,
    pub(super) paintings: be_lib_stable_hash::HashMap<ScreenId, Painting>,
    pub(super) overflows: be_lib_stable_hash::HashMap<ScreenId, Vec<String>>,
    /// The placement each surface was last painted at (`presented-frame.painted`), so its size
    /// and raster are those of what it holds now, not of what the layout has asked for since.
    /// Kept per surface and pruned against the layout each `publish` brings.
    pub(super) painted: be_lib_stable_hash::HashMap<u32, ScreenPlacement>,
}

impl Shared {
    pub(super) fn publish(
        &mut self,
        layout: &ScreenLayout,
        kept: Vec<ScreenPlacement>,
        frame: Option<Frame>,
    ) {
        self.layout.clone_from(layout);
        self.kept = kept;
        // Pruned only here, against the layout just published: a surface's first present can
        // be heard before the layout that brought it is published (both arrive in one pump).
        // A present is never held behind a layout older than its own (`Runtime::received` holds
        // a frame with the layout it follows), so the layout published here is never older than
        // a surface painted in it.
        let surfaces = self.surfaces();
        self.painted.retain(|surface, _| surfaces.contains(surface));
        let Some(frame) = frame else {
            return;
        };
        if self.frames.len() >= MAX_PENDING_FRAMES {
            self.frames.remove(0);
        }
        self.frames.push(frame);
    }

    pub(super) fn paint(&mut self, painted: &[ScreenPlacement]) {
        for placement in painted {
            self.painted.insert(placement.surface, *placement);
        }
    }

    fn surfaces(&self) -> Vec<u32> {
        self.layout
            .screens
            .iter()
            .chain(&self.kept)
            .map(|placement| placement.surface)
            .collect()
    }
}

thread_local! {
    static PRESENTER: RefCell<Option<Presenter>> = const { RefCell::new(None) };
}

struct Presenter {
    platform: Option<PlatformPresenter>,
}

pub(super) fn install(setup: &beui::native::Setup) -> Availability {
    let Some(gpu) = setup.get::<beui_renderer_wgpu::present::GpuSetup>() else {
        return Availability(Ok(()));
    };
    let platform = build_presenter(&gpu.device, &gpu.queue);
    let availability = Availability(platform.as_ref().map(|_| ()).map_err(Clone::clone));
    // Natively the host's windows are composited from their layers (be-lib-layers): its UI is
    // painted into the root's surfaces, with each anchored view a layer between them. The web
    // places its canvases from the frame's layers instead (`web::canvases`).
    #[cfg(not(target_arch = "wasm32"))]
    beui::native::compose::composite_windows();
    PRESENTER.with(|presenter| {
        *presenter.borrow_mut() = Some(Presenter {
            platform: platform.ok(),
        });
    });
    availability
}

pub(super) fn rendered() -> bool {
    PRESENTER.with(|presenter| presenter.borrow().is_some())
}

pub(super) fn stop() {
    let presenter = PRESENTER.with(|presenter| presenter.borrow_mut().take());
    drop(presenter);
}

pub(super) fn keep(slot: u32, surfaces: &[u32]) {
    PRESENTER.with(|presenter| {
        if let Some(platform) = presenter
            .borrow_mut()
            .as_mut()
            .and_then(|presenter| presenter.platform.as_mut())
        {
            platform.retain(slot, surfaces);
        }
    });
}

pub(super) fn release(slot: u32) {
    PRESENTER.with(|presenter| {
        if let Some(platform) = presenter
            .borrow_mut()
            .as_mut()
            .and_then(|presenter| presenter.platform.as_mut())
        {
            platform.release(slot);
        }
    });
}

