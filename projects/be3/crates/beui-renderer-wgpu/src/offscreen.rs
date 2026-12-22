use std::error::Error;
use std::rc::Rc;

use be_lib_window_system::app::Setup;
use be_lib_window_system::platform::{Changed, Surface};
use be_lib_window_system::window::CursorPixels;
use beui_core::context::RendererInfo;
use beui_core::frame_output::WindowOutput;
use beui_runner::renderer::Capture;
use beui_runner::renderer::Renderer;
use beui_types::{Color32, CursorIcon, Vec2, WindowId};

use crate::present::{
    Gpu, GpuSetup, OpenDevice, Presented, Target, create_offscreen, create_pictured,
};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct OffscreenSurface {
    gpu: Gpu,
    target: Target,
    /// The window it draws and what shows its picture, where the platform does
    /// (`Surface::Pictured`).
    shown: Option<(WindowId, Rc<Shows>)>,
}

/// What shows the pictures drawn of a program's windows: a platform that puts them on the
/// screen itself. Once their device is lost they are drawn no more: the platform's session ends.
pub struct Shows {
    /// Takes the window's picture each time it was drawn, and where that changed it.
    pub picture: Box<dyn Fn(WindowId, &wgpu::Texture, Changed)>,
    /// Draws an icon at a scale, as `Renderer::cursor` does.
    pub cursor: fn(&GpuSetup, CursorIcon, f32) -> Option<CursorPixels>,
}

impl OffscreenSurface {
    pub async fn new(
        width: u32,
        height: u32,
        open_device: OpenDevice,
    ) -> Result<Self, Box<dyn Error>> {
        let gpu = create_offscreen(FORMAT, open_device).await?;
        Ok(Self {
            target: Target::offscreen(&gpu, width, height),
            gpu,
            shown: None,
        })
    }

    /// Draws the program's windows in `format` on a device opened on `adapter` with
    /// `extensions`, and hands each picture to `shows`: this one the main window's, and those
    /// `beside` it the others'.
    pub fn pictured(
        adapter: (wgpu::Instance, wgpu::Adapter),
        extensions: &'static [&'static std::ffi::CStr],
        format: wgpu::TextureFormat,
        shows: Shows,
    ) -> Result<Self, Box<dyn Error>> {
        let gpu = create_pictured(adapter, extensions, format)?;
        Ok(Self {
            // Its size comes with the first display.
            target: Target::offscreen(&gpu, 0, 0),
            gpu,
            shown: Some((WindowId::MAIN, Rc::new(shows))),
        })
    }

    pub fn setup(&self) -> GpuSetup {
        self.gpu.setup()
    }
}

impl Renderer for OffscreenSurface {
    fn info(&self) -> RendererInfo {
        self.gpu.info()
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(self.setup());
    }

    fn lose_device(&mut self) -> bool {
        // The platform's session ends once it is lost, rather than recovering.
        if self.shown.is_some() {
            return false;
        }
        self.gpu.device.destroy();
        // Its lost callback marks it stale (`Lost::watch`), and is run by the poll that finds the
        // device's last submission done: a poll that does not wait may find it still drawing.
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        true
    }

    fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        if self.shown.is_some() || !self.gpu.stale() {
            return Ok(false);
        }
        let (width, height) = self.target.size();
        pollster::block_on(self.gpu.reopen(None))?;
        self.target = Target::offscreen(&self.gpu, width, height);
        Ok(true)
    }

    fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        let shown = match (surface, &self.shown) {
            (Surface::Pictured { window, .. }, Some((_, shows))) => {
                Some((window, Rc::clone(shows)))
            }
            (Surface::Offscreen { .. }, None) => None,
            _ => return Err("an offscreen window is drawn as the main one is".into()),
        };
        let gpu = self.gpu.beside();
        Ok(Box::new(Self {
            target: Target::offscreen(&gpu, width, height),
            gpu,
            shown,
        }))
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.target.resize(&self.gpu, width, height);
    }

    fn physical(&self) -> Option<Vec2> {
        self.target.physical()
    }

    fn prepare(&mut self, output: &WindowOutput, scale: f32, background: Color32) -> bool {
        self.target
            .prepare(&mut self.gpu, output, scale, background)
    }

    fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        self.target.note(output, scale, background);
    }

    fn present(&mut self, background: Color32) -> bool {
        let again = matches!(
            self.target.present(&mut self.gpu, background),
            Presented::Again
        );
        if let Some((window, shows)) = &self.shown
            && let Some((picture, changed)) = self.target.take_drawn()
        {
            (shows.picture)(*window, picture, changed);
        }
        again
    }

    fn cursor(&mut self, icon: CursorIcon, scale: f32) -> Option<CursorPixels> {
        let (_, shows) = self.shown.as_ref()?;
        (shows.cursor)(&self.gpu.setup(), icon, scale)
    }

    fn capture(&mut self) -> Option<Capture> {
        self.target.capture(&self.gpu)
    }
}
