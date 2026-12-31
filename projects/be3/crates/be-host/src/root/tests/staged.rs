//! A window of the host's drawn for a test, with what each frame of it drew anew under its glass.

use be_lib_glass::{GlassLook, NAME};
use be_lib_layers::{Layer, LayerList, Surface, WindowLayers};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use beui::color::Color32;
use beui::{Pos2, Rect, vec2};
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_renderer_wgpu::present::{GpuSetup, OpenDevice};
use beui_runner::renderer::Renderer as _;

use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::Presents;
use crate::root::window::Surfaces;

pub(super) const SIZE: (u32, u32) = (480, 400);
const BACKGROUND: Color32 = Color32::from_rgb(12, 14, 20);

pub(super) struct Staged {
    window: OffscreenSurface,
    pub(super) gpu: GpuSetup,
    document: beui::native::Document,
    surfaces: Surfaces,
    context: beui::native::Context,
}

impl Staged {
    pub(super) fn new() -> Self {
        let window = OffscreenSurface::new(SIZE.0, SIZE.1, OpenDevice::default());
        let window = beui_host_window::block_on(window).expect("a GPU draws the window");
        let gpu = window.setup();
        let (document, mut surfaces) = Surfaces::document(false, Some([12, 14, 20, 255]));
        let waker = be_lib_window_system::app::Waker::new(|| {});
        let mut setup = be_lib_window_system::app::Setup::new(waker);
        window.provide(&mut setup);
        let display = be_wasm_host::Display::pending();
        display.connect(gpu.device.clone(), gpu.queue.clone());
        surfaces.connect(&setup, &display);
        surfaces.glass_made(&gpu.device);
        let context = beui_host::native::context();
        Self {
            window,
            gpu,
            document,
            surfaces,
            context,
        }
    }

    /// Shows `layers`, whose surfaces are `presented` by index, and draws them at `scale`: how much
    /// was drawn anew of what lies under the topmost glass and of that glass, as shares of the
    /// window.
    pub(super) fn frame(
        &mut self,
        layers: Vec<Layer>,
        presented: &[Presents],
        scale: f32,
    ) -> (f32, f32) {
        let before = self.surfaces.drew();
        let list = LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers,
            }],
        };
        let shown = |surface| match surface {
            Surface::Root(index) => Some(presented[index as usize].shown()),
            _ => None,
        };
        self.surfaces.show(false, shown, list, &mut self.document);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(SIZE.0 as f32, SIZE.1 as f32));
        let document = &mut self.document;
        let output = self.context.run(|context| document.show(context, screen));
        let mut output = output.main().clone();
        assert!(output.damaged().is_some(), "each frame changes something");
        if scale != 1.0 {
            output.damage = screen.into();
        }
        self.window.prepare(&output, scale, BACKGROUND);
        self.window.present(BACKGROUND);
        let drew = self.surfaces.drew();
        let share = |pixels: u64| pixels as f32 / (SIZE.0 * SIZE.1) as f32;
        (share(drew.0 - before.0), share(drew.1 - before.1))
    }

    /// How many bytes the pictures its glass is drawn into take.
    pub(super) fn glass_bytes(&self) -> u64 {
        self.surfaces.glass_bytes()
    }

    /// Has the next frame drawn from nothing.
    pub(super) fn forget(&self) {
        self.surfaces.hide();
    }

    /// The pixels of the last frame.
    pub(super) fn pixels(&mut self) -> Vec<u8> {
        self.window.capture().expect("it is read back").rgba
    }
}

/// One pane of glass over all of `rect`, in the points of `over`'s window.
pub(super) fn slab(over: &Layer, index: usize, rect: Rect) -> Layer {
    let look = GlassLook {
        frost: 0.085,
        ..GlassLook::CLEAR
    };
    let effect = EffectSlab {
        effect: NAME.to_owned(),
        panes: vec![EffectPane {
            rect,
            radii: [8.0; 4],
            fill: [200, 90, 30, 255],
            params: look.params(),
        }],
    };
    Layer::effect(over, index, effect)
}
