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
        setup.provide(self.gpu.setup());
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
        self.gpu.device.destroy();
        // Its lost callback marks it stale (`Lost::watch`), and is run by the poll that finds the
        // device's last submission done: a poll that does not wait may find it still drawing.
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        true
    }

    fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        if !self.gpu.stale() {
            return Ok(false);
        }
        let attached = self.target.attached();
        let (width, height) = self.target.size();
        self.target.detach();
        let probe = pollster::block_on(self.gpu.reopen(Some(self.window.clone())))?
            .ok_or("no surface was made for the window")?;
        self.target = Target::new(self.gpu.format);
        match attached {
            true => self.target.attach(&self.gpu, probe, width, height)?,
            false => self.target.resize(&self.gpu, width, height),
        }
        Ok(true)
    }

    fn detach(&mut self) {
        self.target.detach();
    }

    fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        let Surface::Native(window) = surface else {
            return Err("a native window draws into a native surface".into());
        };
        let gpu = self.gpu.beside();
        let mut beside = Self {
            target: Target::new(gpu.format),
            gpu,
            window: window.clone(),
        };
        beside.attach(window, width, height)?;
        Ok(Box::new(beside))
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
