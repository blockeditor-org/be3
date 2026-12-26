//! The device the apps a host loads draw on, which may come after they load: a host starts its
//! apps before its window, and the GPU with it, exist (projects/be3/decisions/host_startup_overlaps_app_loading.md).

use std::sync::{Arc, Condvar, Mutex};

use be_wasm_gpu_host::{Gpu, Imports};

use crate::kept_pipelines::{self, Pipelines, PipelinesMade};

/// A device, and the pipelines the apps that draw on it share.
#[derive(Clone)]
pub(crate) struct Drawn {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) pipelines: Pipelines,
}

impl Drawn {
    pub(crate) fn on(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let pipelines = kept_pipelines::on(&device);
        Self {
            device,
            queue,
            pipelines,
        }
    }

    /// An app's gpu on it.
    pub(crate) fn gpu(self, imports: &Imports) -> Gpu {
        Gpu::new(self.device, self.queue)
            .sharing(Arc::clone(imports))
            .sharing_pipelines(self.pipelines.shared)
            .growing()
    }
}

/// The host's device as the apps it loads draw on it (`Host::drawing`): given now
/// (`Display::ready`), or once the window that has it exists (`Display::pending`, `connect`).
/// An app that reaches the gpu before then waits on its own thread until it is connected, or
/// is told why there is none (`fail`). Clones share the one device.
#[derive(Clone, Default)]
pub struct Display(Arc<Shared>);

#[derive(Default)]
struct Shared {
    device: Mutex<Option<Result<Drawn, String>>>,
    connected: Condvar,
}

impl Display {
    /// A display on `device`, which apps draw on at once.
    pub fn ready(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let display = Self::pending();
        display.connect(device, queue);
        display
    }

    /// A display that never has a device, for `why`: that of a host that draws nothing.
    pub fn none(why: String) -> Self {
        let display = Self::pending();
        display.fail(why);
        display
    }

    /// A display whose device comes later (`connect`).
    pub fn pending() -> Self {
        Self::default()
    }

    /// Gives it `device`, which the apps waiting on it then draw on. A display already
    /// connected, or failed, keeps what it had.
    pub fn connect(&self, device: wgpu::Device, queue: wgpu::Queue) {
        self.settle(Ok(Drawn::on(device, queue)));
    }

    /// Says it has no device, for `why`: each app that reaches the gpu is told so.
    pub fn fail(&self, why: String) {
        self.settle(Err(why));
    }

    fn settle(&self, device: Result<Drawn, String>) {
        let mut held = self
            .0
            .device
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        if held.is_none() {
            *held = Some(device);
            self.0.connected.notify_all();
        }
    }

    /// Whether it has a device, or may yet have one.
    pub fn draws(&self) -> bool {
        let held = self
            .0
            .device
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        !matches!(&*held, Some(Err(_)))
    }

    /// Its device, if it was connected yet.
    pub fn device(&self) -> Option<(wgpu::Device, wgpu::Queue)> {
        self.drawn().map(|drawn| (drawn.device, drawn.queue))
    }

    /// Gives it the device `other` was connected to, and what is shared on it, if `other` was:
    /// for a second display of one window's.
    pub fn connect_beside(&self, other: &Self) -> bool {
        let drawn = other.drawn();
        let connected = drawn.is_some();
        if let Some(drawn) = drawn {
            self.settle(Ok(drawn));
        }
        connected
    }

    /// Makes a pipeline of the host's own on its device with `make`, given the driver's cache if
    /// one is kept, and counts it with the apps' (`pipelines`).
    pub fn making<P>(&self, make: impl FnOnce(Option<&wgpu::PipelineCache>) -> P) -> P {
        match self.drawn() {
            Some(drawn) => drawn.pipelines.shared.making(make),
            None => make(None),
        }
    }

    /// The pipelines made on its device since the start, once it has one.
    pub fn pipelines(&self) -> Option<PipelinesMade> {
        self.drawn()
            .map(|drawn| drawn.pipelines.made(&drawn.device))
    }

    pub(crate) fn drawn(&self) -> Option<Drawn> {
        let held = self
            .0
            .device
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        held.as_ref()
            .and_then(|device| device.as_ref().ok().cloned())
    }

    /// Its device, waiting until it is connected, or why it has none.
    pub(crate) fn wait(&self) -> Result<Drawn, String> {
        let held = self
            .0
            .device
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let held = self
            .0
            .connected
            .wait_while(held, |device| device.is_none())
            .unwrap_or_else(|held| held.into_inner());
        held.clone().expect("connected")
    }
}
