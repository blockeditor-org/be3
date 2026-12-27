use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use be_lib_geometry::Pos2;
use be_lib_layers::{LayerId, LayerList, WindowLayers};
use be_lib_ui_types::input::{Input, decode};
use be_sdk_root::OwnSurface;
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture, spawn};
use be_wasm_root_api::{
    FrameDone, FrameRequest, PlacedWindow, WindowSize,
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
    gpu: RefCell<Option<(wgpu::Device, wgpu::Queue, Copier)>>,
    /// Its window, which the compositor's fills but for a part until the first picture came.
    size: Cell<Option<WindowSize>>,
    draws_on: Cell<bool>,
    first: Half,
    last: Half,
}

/// A half of its window, and the picture it draws there.
struct Half {
    surface: RefCell<OwnSurface>,
    held: Cell<Option<u64>>,
    texture: RefCell<Option<wgpu::Texture>>,
}

impl Half {
    fn new(surface: u32) -> Self {
        Self {
            surface: RefCell::new(OwnSurface::new(surface, (1, 1))),
            held: Cell::default(),
            texture: RefCell::default(),
        }
    }

    fn draw(
        &self,
        size: (u32, u32),
        (device, queue, copier): &(wgpu::Device, wgpu::Queue, Copier),
    ) -> Result<(), String> {
        self.surface.borrow_mut().resize(size);
        let surface = self.surface.borrow();
        let into = be_wasm_gpu_guest::texture(surface.acquire()?)?;
        let image = self.held.get().and_then(be_wasm_gpu_guest::import_texture);
        if let Some(texture) = image {
            *self.texture.borrow_mut() = Some(texture);
        }
        if let Some(texture) = &*self.texture.borrow() {
            let view = wgpu::TextureViewDescriptor::default();
            let mut encoder = device.create_command_encoder(&Default::default());
            let source = copier.source(device, &texture.create_view(&view));
            copier.draw(&mut encoder, &source, &into.create_view(&view));
            queue.submit([encoder.finish()]);
            surface.present(None);
        }
        Ok(())
    }
}

impl Root {
    async fn hear_pictures(self) {
        let mut seen = 0;
        while let Ok(pictures) = compositor::pictures(seen).await {
            seen = pictures.generation;
            let image = pictures.windows.iter().find_map(|picture| picture.image);
            if self.0.first.held.get().is_none() && image.is_some() {
                self.0.first.held.set(image);
                self.place(1.0);
            }
            self.0.last.held.set(image);
            self.0.waker.wake();
        }
    }

    /// Has the compositor's window be `part` of its own.
    fn place(&self, part: f32) {
        let Some(size) = self.0.size.get() else {
            return;
        };
        let window = PlacedWindow {
            window: None,
            size: WindowSize {
                width: size.width * part,
                ..size
            },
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
    }

    fn frame(&self, request: &FrameRequest) -> Result<FrameDone, String> {
        let size = request.windows[0].size;
        if self.0.gpu.borrow().is_none() {
            let (device, queue) = be_wasm_gpu_guest::request_device(&wgpu::DeviceDescriptor {
                required_limits: be_wasm_gpu_guest::limits(),
                ..Default::default()
            })?;
            let copier = Copier::new(&device, FORMAT, None);
            *self.0.gpu.borrow_mut() = Some((device, queue, copier));
            self.0.size.set(Some(size));
            self.place(0.8);
            spawn(self.clone().hear_pictures());
        }
        let half = size.width / 2.0;
        let pixels = |points: f32| (points * size.pixels_per_point) as u32;
        let mut layers = Vec::new();
        for (index, shown) in [&self.0.first, &self.0.last].into_iter().enumerate() {
            let gpu = self.0.gpu.borrow();
            let gpu = gpu.as_ref().ok_or("it has no device")?;
            shown.draw((pixels(half), pixels(size.height)), gpu)?;
            let at = Pos2::new(half * index as f32, 0.0);
            let surface = shown.surface.borrow();
            layers.push(surface.layer(LayerId(index as u64), at, size.pixels_per_point));
        }
        Ok(FrameDone {
            layers: Some(
                LayerList {
                    windows: vec![WindowLayers {
                        window: None,
                        layers,
                    }],
                }
                .encode(),
            ),
            next: self.0.draws_on.get().then_some(request.time),
            owes: Vec::new(),
            windows: Vec::new(),
            host_input: Vec::new(),
            apps_in_use: None,
            window_requests: Vec::new(),
            locked: false,
            shows: be_wasm_root_api::Shows::Opened,
            unsaved: false,
            went_without: false,
            rounds: 0,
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
        for event in decode(&events).expect("its host hands it input") {
            match event.input {
                Input::Key(key) if key.pressed && key.key == Some(crate::DRAWS_ON) => {
                    self.0.draws_on.set(true);
                }
                Input::Key(key) if key.pressed && key.key == Some(crate::TRAPS) => {
                    panic!("it was told to trap");
                }
                _ => {}
            }
        }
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

    fn window(&self) -> LocalFuture<Option<paintings::WholeWindow>> {
        Box::pin(async { None })
    }
}

struct Shown(Executor);

impl Guest for Shown {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let root = Root(Rc::new(State {
            waker,
            gpu: RefCell::default(),
            size: Cell::default(),
            draws_on: Cell::default(),
            first: Half::new(0),
            last: Half::new(1),
        }));
        Ok(Self(be_wasm_root_api::executor(root, |_, _, _| None)))
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        be_wasm_gpu_guest::poll();
        self.0.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Shown);
