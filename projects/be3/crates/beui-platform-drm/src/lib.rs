mod cursors;
mod density;
mod display;
mod epaper;
mod escape;
mod flips;
mod gpu;
mod hardware;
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
pub use runner::{Loop, Session};
pub use screen_input::{Region, RegionState, ScreenInput, ScreenInputState, Side, Wall, WallState};
pub use screenshot::Screenshots;

use be_lib_ui_types::WindowId;
use be_lib_window_system::app::App;
use be_lib_window_system::platform::{Changed, Lost, Platform, Running};

/// What opens the GPU device the displays are scanned out from, which the program draws its
/// windows on: the program's renderer side, which makes the device it draws on (be-host's, through
/// OpenXR when a headset is on), not the platform.
pub trait OpensDevice {
    /// Opens a device on `adapter`, the one driving the displays, with `extensions` enabled
    /// where it has them, for scanout, before the program is resumed. What the program then
    /// draws with draws each window (`Surface::Pictured`) into a picture in `format` on it, which
    /// it hands to `pictures` each time it drew.
    fn open(
        &self,
        adapter: (wgpu::Instance, wgpu::Adapter),
        extensions: &'static [&'static std::ffi::CStr],
        format: wgpu::TextureFormat,
        pictures: Pictures,
    ) -> Result<Opened, String>;
}

/// What `OpensDevice` opened: the device, its queue, and what says it was lost.
pub struct Opened {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub lost: Lost,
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

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running {
        Box::pin(async move { runner::run(app, self.opens.as_ref()) })
    }
}
