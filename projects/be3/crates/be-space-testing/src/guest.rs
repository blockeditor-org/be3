use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use be_lib_geometry::Pos2;
use be_lib_layers::{LayerId, LayerList, WindowLayers};
use be_sdk_root::OwnSurface;
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture, spawn};
use be_wasm_root_api::{
    FrameDone, FrameRequest, PlacedWindow,
    compositor::{Fit, guest as compositor},
    frames,
    input::{self, FileDrag},
    paintings,
};
use beui_renderer_wgpu::mips::Copier;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Clone)]
struct Root(Rc<State>);

struct State {
    waker: Waker,
    surface: RefCell<OwnSurface>,
    gpu: RefCell<Option<(wgpu::Device, wgpu::Queue, Copier)>>,
    held: Cell<Option<u64>>,
    texture: RefCell<Option<wgpu::Texture>>,
}

impl Root {
    async fn hear_pictures(self) {
        let mut seen = 0;
        while let Ok(pictures) = compositor::pictures(seen).await {
            seen = pictures.generation;
            let image = pictures.windows.iter().find_map(|picture| picture.image);
            if self.0.held.get().is_none() {
                self.0.held.set(image);
            }
            self.0.waker.wake();
        }
    }

    fn draw(&self) -> Result<(), String> {
        let gpu = self.0.gpu.borrow();
        let (device, queue, copier) = gpu.as_ref().ok_or("it has no device")?;
        let surface = self.0.surface.borrow();
        let into = be_wasm_gpu_guest::texture(surface.acquire()?)?;
        if let Some(texture) = self
            .0
            .held
            .get()
            .and_then(be_wasm_gpu_guest::import_texture)
        {
            *self.0.texture.borrow_mut() = Some(texture);
        }
        if let Some(texture) = &*self.0.texture.borrow() {
            let view = wgpu::TextureViewDescriptor::default();
            let mut encoder = device.create_command_encoder(&Default::default());
            let source = copier.source(device, &texture.create_view(&view));
            copier.draw(&mut encoder, &source, &into.create_view(&view));
            queue.submit([encoder.finish()]);
            surface.present(None);
        }
        Ok(())
    }

    fn frame(&self, request: &FrameRequest) -> Result<FrameDone, String> {
        let size = request.windows[0].size;
        if self.0.gpu.borrow().is_none() {
            let (device, queue) = be_wasm_gpu_guest::request_device(&wgpu::DeviceDescriptor {
                required_limits: be_wasm_gpu_guest::limits(),
                ..Default::default()
            })?;
            let copier = Copier::new(&device, FORMAT);
            *self.0.gpu.borrow_mut() = Some((device, queue, copier));
            let window = PlacedWindow {
                window: None,
                size,
                focused: true,
                fit: Some(Fit {
                    xx: 1.0,
                    xy: 0.0,
                    yx: 0.0,
                    yy: 1.0,
                    dx: 0.0,
                    dy: 0.0,
                }),
            };
            let placed = compositor::set_windows(vec![window], Vec::new());
            spawn(async move {
                let _ = placed.await;
            });
            spawn(self.clone().hear_pictures());
        }
        let pixels = |points: f32| (points * size.pixels_per_point) as u32;
        let pixels = (pixels(size.width), pixels(size.height));
        self.0.surface.borrow_mut().resize(pixels);
        self.draw()?;
        let surface = self.0.surface.borrow();
        let layer = surface.layer(LayerId(0), Pos2::ZERO, size.pixels_per_point);
        Ok(FrameDone {
            layers: Some(
                LayerList {
                    windows: vec![WindowLayers {
                        window: None,
                        layers: vec![layer],
                    }],
                }
                .encode(),
            ),
            next: None,
            owes: Vec::new(),
            windows: Vec::new(),
            host_input: Vec::new(),
            apps_in_use: None,
            window_requests: Vec::new(),
            locked: false,
        })
    }
}

impl frames::exports::Guest for Root {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let drawn = self.frame(&request).expect("its host draws");
        Box::pin(async { drawn })
    }
}

impl input::exports::Guest for Root {
    fn deliver(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let said = compositor::deliver(window, scale, events);
        Box::pin(async move {
            let _ = said.await;
        })
    }

    fn act(&self, _window: Option<u64>, _request: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn drag_files(&self, _window: Option<u64>, _drag: FileDrag) -> LocalFuture<()> {
        Box::pin(async {})
    }
}

impl paintings::exports::Guest for Root {
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        Box::pin(async { Vec::new() })
    }

    fn hit(&self, _window: Option<u64>, _x: f32, _y: f32) -> LocalFuture<Option<u64>> {
        Box::pin(async { Some(0) })
    }
}

struct Shown(Executor);

impl Guest for Shown {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let root = Root(Rc::new(State {
            waker,
            surface: RefCell::new(OwnSurface::new(0, (1, 1))),
            gpu: RefCell::default(),
            held: Cell::default(),
            texture: RefCell::default(),
        }));
        Ok(Self(be_wasm_root_api::executor(root, |_, _, _| None)))
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        be_wasm_gpu_guest::poll();
        self.0.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Shown);
