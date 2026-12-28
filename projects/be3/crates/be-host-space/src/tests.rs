use std::{
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use be_host_root::aside::{Ask, Drawn, Handed, Pace};
use be_lib_texture_readback::Alpha;
use be_lib_ui_types::{
    Key,
    input::{Input, Keystroke, encode},
};
use be_wasm_host::{Clock, Display, PresentedTexture, library_file_name};
use be_wasm_root_api::{Device, FrameRequest, ShownWindow, WindowSize};

use super::*;

mod a_frame_begun_before_its_pictures_were_taken_away_shows_nothing_of_them;
mod a_picture_drawn_at_another_size_takes_the_place_of_the_last_with_no_blank_between;
mod a_root_that_traps_says_so_to_a_host_that_goes_on;
mod a_root_whose_host_never_comes_back_draws_on_at_its_own_pace;
mod showing_a_root_the_pictures_it_has_owes_no_frame;
mod with_the_clock_held_each_of_the_hosts_frames_waits_for_one_of_its;

const SPACE: &[u8] = include_bytes!(env!("SPACE_WASM"));
const LIBRARIES: [&[u8]; 2] = [
    include_bytes!(env!("BASE_LIBRARY_WASM")),
    include_bytes!(env!("BEUI_LIBRARY_WASM")),
];

/// Far enough off that a root that draws at all draws before it.
const PATIENT: Duration = Duration::from_secs(60);

const IMAGE: u64 = 1;

/// A host of be-space-testing's root, which shows it one picture.
struct Host {
    device: wgpu::Device,
    queue: wgpu::Queue,
    space: Space,
    woken: Receiver<()>,
}

impl Host {
    fn start() -> Self {
        be_host_shipped::use_assets(|path| {
            let named =
                |library: &&[u8]| path == library_file_name(&be_wasm_dylink::identity(library));
            match path == be_space_testing::ENTRY {
                true => Some(SPACE),
                false => LIBRARIES.into_iter().find(named),
            }
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("no file is shipped as {path}"))
        });
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("the test has lavapipe");
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .expect("lavapipe gives a device");
        let space = Space::start(Start {
            app: be_space_testing::ENTRY.to_owned(),
            device: Device::default(),
            display: Display::ready(device.clone(), queue.clone()),
            clock: Clock::default(),
            pacer: None,
        })
        .expect("its thread starts");
        let (wake, woken) = mpsc::channel();
        space.on_wake(move || {
            let _ = wake.send(());
        });
        Self {
            device,
            queue,
            space,
            woken,
        }
    }

    fn ask(&self, time: Duration, pace: Pace) {
        self.space.ask(Ask {
            request: FrameRequest {
                time: u64::try_from(time.as_nanos()).expect("a short time"),
                wall_clock: 0,
                utc_offset: 0,
                preferences: Vec::new(),
                windows: vec![ShownWindow {
                    window: None,
                    size: WindowSize {
                        width: 64.0,
                        height: 32.0,
                        pixels_per_point: 1.0,
                    },
                    safe_area: Default::default(),
                }],
                reports: Vec::new(),
                held: None,
                presents_late: false,
                clock_stopped: matches!(pace, Pace::Turns(_)),
                stepped_while_recent: true,
                host_popups: Vec::new(),
                displays: Vec::new(),
            },
            pace,
            wall: None,
        });
    }

    fn press(&self, key: Key) {
        let press = Input::Key(Keystroke {
            key: Some(key),
            pressed: true,
            ..Keystroke::default()
        });
        self.space.hand(vec![Handed::Input {
            scale: 1.0,
            events: encode(&[press.into()]),
        }]);
    }

    /// Shows the root a picture filled with red, which `clear` empties.
    fn show(&self) -> wgpu::Texture {
        let picture = self.offer(IMAGE);
        self.space.show(vec![shown(Some(IMAGE))], Vec::new());
        picture
    }

    /// Offers the root the image `image`, filled with red.
    fn offer(&self, image: u64) -> wgpu::Texture {
        let picture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a picture"),
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.fill(&picture, wgpu::Color::RED);
        self.space.offer(image, Some(picture.clone()));
        picture
    }

    fn fill(&self, picture: &wgpu::Texture, color: wgpu::Color) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &picture.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.queue.submit([encoder.finish()]);
    }

    /// The next frame it draws, which the host asks for no more than it did.
    fn drawn(&self) -> Drawn {
        loop {
            if let Some(drawn) = self.space.take().expect("it draws").drawn {
                return drawn;
            }
            self.woken.recv_timeout(PATIENT).expect("it draws on");
        }
    }

    /// Whether `drawn` shows any red.
    fn red(&self, drawn: &Drawn) -> bool {
        let mut surfaces = drawn.surfaces.values();
        surfaces.any(|surface| self.reds(surface).contains(&true))
    }

    /// Whether the half of `drawn` where the root draws the last picture it was given is red.
    fn shows_the_last(&self, drawn: &Drawn) -> bool {
        let layers = drawn
            .layers
            .windows
            .iter()
            .flat_map(|window| &window.layers);
        let last = layers.filter_map(|layer| match layer.surface {
            be_lib_layers::Surface::Root(surface) if layer.id.0 == 1 => Some(surface),
            _ => None,
        });
        last.filter_map(|surface| drawn.surfaces.get(&surface))
            .any(|surface| !self.reds(surface).contains(&false))
    }

    /// Which pixels of `surface` are red.
    fn reds(&self, surface: &PresentedTexture) -> Vec<bool> {
        let read = be_lib_texture_readback::read(
            &self.device,
            &self.queue,
            &surface.texture,
            Alpha::Opaque,
        );
        let read = read.expect("its surface is read back");
        let pixels = read.rgba.chunks_exact(4);
        pixels.map(|pixel| pixel[0] > 0).collect()
    }
}

/// The compositor's one window, showing `image`.
fn shown(image: Option<u64>) -> Picture {
    Picture {
        window: None,
        image,
        drawn: 1,
        cursor: "default".to_owned(),
        pointer_locked: false,
        every_sample: false,
    }
}
