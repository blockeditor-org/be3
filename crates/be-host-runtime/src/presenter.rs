use std::cell::RefCell;

use super::backend::Availability;

#[cfg(not(target_arch = "wasm32"))]
use super::surface::{Presenter as PlatformPresenter, presenter as build_presenter};
#[cfg(target_arch = "wasm32")]
use super::web::presenter::{Presenter as PlatformPresenter, presenter as build_presenter};

pub(super) trait SurfacePresenter {
    type Frame;

    fn retain(&mut self, slot: u32, surfaces: &[u32]);

    fn release(&mut self, slot: u32);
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

