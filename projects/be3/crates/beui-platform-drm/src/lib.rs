mod cursors;
mod density;
mod display;
mod epaper;
mod escape;
mod flips;
mod gpu;
mod input;
mod keyboard;
mod keys;
mod layout;
mod modes;
mod output;
mod outputs;
mod pacing;
mod plan;
mod pointing;
mod problems;
mod recovery;
mod rotation;
mod runner;
mod screen;
mod screen_input;
mod screenshot;
mod swapchain;
mod wake;

pub use display::{DisplayConfig, DisplayControl, DisplayMode, DisplayUse, Monitor};
pub use epaper::Epaper;
pub use flips::{Flip, Flips};
pub use gpu::{CursorImage, SoftwareCursor};
pub use input::{
    InputConfig, InputControl, InputDevice, InputFilter, PointerDevice, PointerSettings,
    PointerSpeed, Pointing, RawInput, SharedFilter,
};
pub use problems::Problems;
pub use rotation::Rotation;
pub use runner::{Loop, Session, run};
pub use screen_input::{Region, RegionState, ScreenInput, ScreenInputState, Side, Wall, WallState};
pub use screenshot::Screenshots;

use be_lib_ui_types::WindowId;
use be_lib_window_system::platform::Changed;
use beui_runner::renderer::Renderer;
use beui_runner::{Launch, Platform};

/// What opens the GPU device the displays are scanned out from and draws the program's windows on
/// it: the program's renderer side, which makes the device it draws on (be-host's, through OpenXR
/// when a headset is on), not the platform.
pub trait OpensDevice {
    /// Opens a device on `adapter`, the one driving the displays, with `extensions` enabled
    /// where it has them, for scanout, and a renderer that draws each window into a picture in
    /// `format`, which it hands to `pictures` each time it drew.
    fn open(
        &self,
        adapter: (wgpu::Instance, wgpu::Adapter),
        extensions: &'static [&'static std::ffi::CStr],
        format: wgpu::TextureFormat,
        pictures: Pictures,
    ) -> Result<Opened, String>;
}

/// What `OpensDevice` opened: the device, its queue, what says it was lost, and what draws the
/// program's windows on it.
pub struct Opened {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub lost: beui_host::native::Lost,
    pub renderer: Box<dyn Renderer>,
}

/// Takes the picture of a window each time the program drew it, and where that changed it, for the
/// displays to show.
pub type Pictures = Box<dyn Fn(WindowId, &wgpu::Texture, Changed)>;

/// The login session's displays and input, on the device `opens` opens (`OpensDevice`).
pub struct Drm {
    pub opens: Box<dyn OpensDevice>,
}

impl Platform for Drm {
    fn name(&self) -> &'static str {
        "drm"
    }

    fn run(self: Box<Self>, launch: Launch) -> be_lib_window_system::platform::Running {
        Box::pin(async move { run(launch, self.opens.as_ref()) })
    }
}
