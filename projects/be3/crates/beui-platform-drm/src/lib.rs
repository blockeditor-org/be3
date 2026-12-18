mod cursors;
mod density;
mod display;
mod displays;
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
pub use displays::{Display, Displays};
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

use beui_runner::{Launch, Platform};

/// What opens the GPU device the displays are scanned out from: the program's renderer side,
/// which makes the device it draws on (be-host's, through OpenXR when a headset is on), not the
/// platform.
pub trait OpensDevice {
    /// Opens a device on `adapter`, the one driving the displays, with `extensions` enabled
    /// where it has them, for scanout: the device, its queue, and what says it was lost.
    fn open(
        &self,
        adapter: &wgpu::Adapter,
        extensions: &'static [&'static std::ffi::CStr],
    ) -> Result<(wgpu::Device, wgpu::Queue, beui_host::native::Lost), String>;
}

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
