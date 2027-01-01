use std::error::Error;
use std::sync::Arc;

use be_lib_window_system::app::Setup;
use be_lib_window_system::platform::{Surface, WindowHandle};
use beui_core::context::RendererInfo;
use beui_core::frame_output::WindowOutput;
use beui_runner::renderer::Renderer;
use beui_types::Color32;
use beui_types::Vec2;

use crate::present::{Gpu, OpenDevice, Presented, Target, create_gpu};

pub struct WindowSurface {
    gpu: Gpu,
    target: Target,
    window: Arc<dyn WindowHandle>,
}

impl WindowSurface {
    pub async fn new(
        window: Arc<dyn WindowHandle>,
        open_device: OpenDevice,
    ) -> Result<Self, Box<dyn Error>> {
        let (instance, adapter) = open_device.instance()?;
        let probe = instance.create_surface(window.clone())?;
        let gpu = create_gpu(instance, adapter, &probe, open_device).await?;
        drop(probe);
        Ok(Self {
            target: Target::new(gpu.format),
            gpu,
            window,
        })
    }
}

impl Renderer for WindowSurface {
    fn info(&self) -> RendererInfo {
        self.gpu.info()
    }

    fn provide(&self, setup: &mut Setup) {
        self.gpu.provide(setup);
    }

    fn attach(
        &mut self,
        window: Arc<dyn WindowHandle>,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        self.target.detach();
        self.window = window.clone();
        let surface = self.gpu.instance.create_surface(window)?;
        self.target.attach(&self.gpu, surface, width, height)
    }

    fn lose_device(&mut self) -> bool {
        self.gpu.lose();
        true
    }

    fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        if !self.gpu.stale() {
            return Ok(false);
        }
        let attached = self.target.attached();
        let (width, height) = self.target.size();
        self.target.detach();
        // The window of a surface that went away is gone with it.
        let window = attached.then(|| self.window.clone());
        let probe = pollster::block_on(self.gpu.reopen(window))?;
        self.target = Target::new(self.gpu.format);
        match probe {
            Some(probe) => self.target.attach(&self.gpu, probe, width, height)?,
            None => self.target.resize(&self.gpu, width, height),
        }
        Ok(true)
    }

    fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        let Surface::Native(window) = surface else {
            return Err("a window is drawn beside another window alone".into());
        };
        let gpu = self.gpu.beside();
        let mut target = Target::new(gpu.format);
        target.attach(
            &gpu,
            gpu.instance.create_surface(window.clone())?,
            width,
            height,
        )?;
        Ok(Box::new(Self {
            gpu,
            target,
            window,
        }))
    }

    fn detach(&mut self) {
        self.target.detach();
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

    fn set_vsync(&mut self, vsync: bool) {
        self.target.set_vsync(&self.gpu, vsync);
    }

    fn present(&mut self, background: Color32) -> bool {
        matches!(
            self.target.present(&mut self.gpu, background),
            Presented::Again
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn capture(&mut self) -> Option<beui_runner::renderer::Capture> {
        self.target.capture(&self.gpu)
    }
}
