use be_lib_stable_hash::HashMap;
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use be_lib_window_system::app::Setup;
use be_lib_window_system::platform::{Surface, SurfaceLease, WindowHandle};
use be_lib_window_system::window::CursorPixels;
use beui_core::context::{Context, RendererInfo};
use beui_core::font::FontBackend;
use beui_core::frame_output::WindowOutput;
use beui_types::Color32;
use beui_types::CursorIcon;
use beui_types::Vec2;

pub use beui_core::program::Capture;

/// Platforms draw through this and name no renderer crate. beui-host hands the
/// runner a loader returning `Loaded`; the platform attaches and detaches the
/// renderer through `Runner::rendering`.
pub trait Renderer {
    fn info(&self) -> RendererInfo;

    fn provide(&self, _setup: &mut Setup) {}

    fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        Ok(false)
    }

    /// Destroys the device it draws with, as a lost device is (a driver's `lose-gpu`): it
    /// recovers on a new one at the next frame (`recover`). Whether it had one to destroy.
    fn lose_device(&mut self) -> bool {
        false
    }

    fn attach(
        &mut self,
        _window: Arc<dyn WindowHandle>,
        _width: u32,
        _height: u32,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }

    fn detach(&mut self) {}

    /// A renderer on this one's device, sharing what it uploaded, that draws another window of
    /// the program into `surface`, `width` by `height` pixels, whatever becomes of the window this
    /// one draws. It never recovers: once this
    /// one's device is lost and replaced, the runner makes another.
    fn beside(
        &self,
        _surface: Surface,
        _width: u32,
        _height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        Err("this renderer draws one window".into())
    }

    fn resize(&mut self, width: u32, height: u32);

    fn physical(&self) -> Option<Vec2>;

    fn prepare(&mut self, output: &WindowOutput, scale: f32, background: Color32) -> bool;

    /// Takes an unseen frame (`Runner::set_occluded`). The wgpu target keeps only
    /// what the frame damaged and draws the union of every noted frame's damage the
    /// next time it draws; the default prepares as usual.
    fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        self.prepare(output, scale, background);
    }

    fn present(&mut self, background: Color32) -> bool;

    fn set_vsync(&mut self, _vsync: bool) {}

    fn capture(&mut self) -> Option<Capture> {
        None
    }

    /// `icon` as beui draws it where there is no system cursor (`beui_core::drawn_cursor`),
    /// at `scale` pixels per point, for a platform without system cursors to show
    /// (`PlatformHandle::has_system_cursors`); `None` where it draws nothing.
    fn cursor(&mut self, _icon: CursorIcon, _scale: f32) -> Option<CursorPixels> {
        None
    }
}

pub struct NoRenderer {
    size: Vec2,
}

impl NoRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            size: Vec2::new(width as f32, height as f32),
        }
    }
}

impl Renderer for NoRenderer {
    fn info(&self) -> RendererInfo {
        RendererInfo {
            rows: vec![(
                "Renderer",
                "none: frames are painted but not drawn".to_owned(),
            )],
        }
    }

    fn beside(
        &self,
        _surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        Ok(Box::new(Self::new(width, height)))
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.size = Vec2::new(width as f32, height as f32);
    }

    fn physical(&self) -> Option<Vec2> {
        Some(self.size)
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        true
    }

    fn present(&mut self, _background: Color32) -> bool {
        false
    }
}

/// A renderer loading, which a native loader has done by the time it returns and a web one
/// finishes later (a GPU adapter is asked for asynchronously there).
pub type Loading = Pin<Box<dyn Future<Output = Result<Loaded, Box<dyn Error>>>>>;

/// Loads the renderer that draws into what a platform's window draws into, as it exists.
pub type Load = Box<dyn FnOnce(Surface) -> Loading>;

pub struct Loaded {
    pub renderer: Box<dyn Renderer>,
    pub fonts: Option<Box<dyn FontBackend>>,
}

pub struct Rendering {
    renderer: Box<dyn Renderer>,
    attached: bool,
    vsync: bool,
    /// Each icon drawn at each scale (`Renderer::cursor`), drawn once.
    cursors: HashMap<(CursorIcon, u32), Option<CursorPixels>>,
}

impl Rendering {
    pub fn new(context: &Context, loaded: Loaded) -> Self {
        let Loaded { renderer, fonts } = loaded;
        if let Some(fonts) = fonts {
            context.replace_fonts(fonts);
        }
        context.set_renderer_info(renderer.info());
        Self {
            renderer,
            attached: false,
            vsync: true,
            cursors: HashMap::default(),
        }
    }

    pub fn provide(&self, setup: &mut Setup) {
        self.renderer.provide(setup);
    }

    pub fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        self.renderer.recover()
    }

    pub fn lose_device(&mut self) -> bool {
        self.renderer.lose_device()
    }

    pub fn attach(
        &mut self,
        window: Arc<dyn WindowHandle>,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        self.attached = true;
        self.renderer.attach(window, width, height)
    }

    pub fn attached(&self) -> bool {
        self.attached
    }

    pub fn detach(&mut self) {
        self.attached = false;
        self.renderer.detach();
    }

    pub fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        self.renderer.beside(surface, width, height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
    }

    pub fn physical(&self) -> Option<Vec2> {
        self.renderer.physical()
    }

    pub fn prepare(&mut self, output: &WindowOutput, scale: f32, background: Color32) -> bool {
        self.renderer.prepare(output, scale, background)
    }

    pub fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        self.renderer.note(output, scale, background);
    }

    pub fn present(&mut self, background: Color32) -> bool {
        self.renderer.present(background)
    }

    pub fn capture(&mut self) -> Option<Capture> {
        self.renderer.capture()
    }

    /// `icon` drawn at `scale` (`Renderer::cursor`): drawn the first time it is asked for, and
    /// kept.
    pub fn cursor(&mut self, icon: CursorIcon, scale: f32) -> Option<CursorPixels> {
        let renderer = &mut self.renderer;
        self.cursors
            .entry((icon, scale.to_bits()))
            .or_insert_with(|| match icon {
                CursorIcon::None => None,
                icon => renderer.cursor(icon, scale),
            })
            .clone()
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        if vsync != std::mem::replace(&mut self.vsync, vsync) {
            self.renderer.set_vsync(vsync);
        }
    }
}

/// A renderer that draws to its window only while the window's `SurfaceLease`
/// lasts.
pub struct Leased {
    inner: Box<dyn Renderer>,
    lease: Arc<SurfaceLease>,
    attaching: Arc<std::sync::atomic::AtomicU64>,
    held: Option<u64>,
}

/// Names the lease of the surface the platform attaches next (`Leased`).
#[derive(Clone)]
pub struct Attaching(Arc<std::sync::atomic::AtomicU64>);

impl Attaching {
    pub fn set(&self, lease: u64) {
        self.0.store(lease, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Leased {
    pub fn new(inner: Box<dyn Renderer>, lease: Arc<SurfaceLease>) -> (Self, Attaching) {
        // Not `lease.current()`, which would wait for ever on the load that holds the lease now.
        let attaching = Arc::default();
        let leased = Self {
            inner,
            lease,
            attaching: Arc::clone(&attaching),
            held: None,
        };
        (leased, Attaching(attaching))
    }

    /// `inner`, which already draws to the surface `handed` with `lease`.
    pub fn over(inner: Box<dyn Renderer>, lease: Arc<SurfaceLease>, handed: u64) -> Self {
        let (leased, _) = Self::new(inner, lease);
        Self {
            held: Some(handed),
            ..leased
        }
    }

    /// Runs `draw` with the surface while its lease lasts.
    fn with_surface<R>(&mut self, gone: R, draw: impl FnOnce(&mut dyn Renderer) -> R) -> R {
        let lease = Arc::clone(&self.lease);
        match self.held.and_then(|held| lease.hold(held)) {
            Some(_held) => draw(&mut *self.inner),
            None => gone,
        }
    }

    /// Runs `change` with the surface while its lease lasts, or straight away
    /// while there is no surface to touch.
    fn configure(&mut self, change: impl FnOnce(&mut dyn Renderer)) {
        match self.held {
            Some(_) => self.with_surface((), change),
            None => change(&mut *self.inner),
        }
    }
}

impl Renderer for Leased {
    fn info(&self) -> RendererInfo {
        self.inner.info()
    }

    fn provide(&self, setup: &mut Setup) {
        self.inner.provide(setup);
    }

    /// Recovering makes a surface from the window while one is attached, and so holds it. With
    /// none, it recovers for the program's other windows, which draw on the same device.
    fn recover(&mut self) -> Result<bool, Box<dyn Error>> {
        match self.held {
            Some(_) => self.with_surface(Ok(false), |inner| inner.recover()),
            None => self.inner.recover(),
        }
    }

    fn lose_device(&mut self) -> bool {
        self.inner.lose_device()
    }

    fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        self.inner.beside(surface, width, height)
    }

    fn attach(
        &mut self,
        window: Arc<dyn WindowHandle>,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        let lease = self.attaching.load(std::sync::atomic::Ordering::Relaxed);
        self.held = Some(lease);
        self.with_surface(Ok(()), |inner| inner.attach(window, width, height))
    }

    fn detach(&mut self) {
        self.held = None;
        self.inner.detach();
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.configure(|inner| inner.resize(width, height));
    }

    fn physical(&self) -> Option<Vec2> {
        self.inner.physical()
    }

    fn prepare(&mut self, output: &WindowOutput, scale: f32, background: Color32) -> bool {
        self.with_surface(false, |inner| inner.prepare(output, scale, background))
    }

    fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        self.inner.note(output, scale, background);
    }

    fn present(&mut self, background: Color32) -> bool {
        self.with_surface(false, |inner| inner.present(background))
    }

    fn set_vsync(&mut self, vsync: bool) {
        self.configure(|inner| inner.set_vsync(vsync));
    }

    fn capture(&mut self) -> Option<Capture> {
        self.with_surface(None, |inner| inner.capture())
    }
}

#[cfg(test)]
mod tests;
