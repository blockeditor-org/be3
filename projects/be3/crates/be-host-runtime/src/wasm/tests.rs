use be_sdk_api::EditorInstanceId;
use be_sdk_api::HelloAccepted;
use be_sdk_api::OpenBlock;
use be_sdk_api::Opening;
use be_sdk_api::OpeningKind;
use be_sdk_api::ParentView;
use be_sdk_api::ScreenId;
use be_sdk_api::ScreenRequest;
use be_sdk_api::ViewId;
use be_sdk_api::ViewPlacement;
use be_sdk_api::ViewportMetrics;
use be_sdk_api::app::embed as app;
use be_sdk_api::app::embed::Editor;
use be_sdk_api::host::embed::Call;
use be_sdk_api::ops::Connection;
use be_sdk_api::ops::Incoming;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Side;
use be_wasm_host::{App, Host};

mod a_standalone_triangle_paints_what_the_triangle_linked_against_its_library_paints;
mod the_sandbox_an_app_is_served_finds_only_its_workers;

const SURFACE: u32 = 1;
const WIDTH: u32 = 320;
const HEIGHT: u32 = 200;

fn device() -> (wgpu::Device, wgpu::Queue) {
    let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
            compatible_surface: None,
        },
    ))
    .expect("no graphics adapter is available");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("the adapter did not provide a device")
}

struct Session {
    connection: Connection,
    draw: Option<OpId>,
    drawn: bool,
}

impl Session {
    fn new() -> Self {
        Self {
            connection: Connection::new(Side::Host),
            draw: None,
            drawn: false,
        }
    }

    fn step(&mut self, app: &mut App) {
        app.deliver(self.connection.take_outbound());
        app.step().expect("the app steps");
        self.hear(app);
    }

    fn hear(&mut self, app: &mut App) {
        for item in app.take_outbound() {
            self.connection
                .receive(&item)
                .expect("the host reads what the app sends");
        }
        let mut answered = false;
        while let Some(event) = self.connection.next_event() {
            match event {
                Incoming::Started(started) if Call::accepts(&started) => {
                    if let Some(Call::Connect { reply, .. }) =
                        Call::accept(&mut self.connection, started)
                    {
                        reply.send(&mut self.connection, &accepted());
                        answered = true;
                    }
                }
                Incoming::Completed { op, outcome } if Some(op) == self.draw => {
                    self.drawn = matches!(outcome, Outcome::Ok(_));
                }
                _ => {}
            }
        }
        if answered {
            self.step(app);
        }
    }
}

fn accepted() -> HelloAccepted {
    HelloAccepted {
        host_name: "test host".to_owned(),
        surface: Some(be_sdk_api::SurfaceSpec {
            format: be_sdk_api::SurfaceFormat::Rgba8Unorm,
            render: true,
        }),
        preferences: be_sdk_api::Preferences::default(),
    }
}

fn opening(editor: [u8; 16]) -> Opening {
    Opening {
        instance: EditorInstanceId(1),
        editor,
        account_id: [3; 16],
        organization_id: [4; 16],
        client_id: [5; 16],
        offers_share: true,
        kind: OpeningKind::Block(OpenBlock {
            block_id: [1; 16],
            block_type: [2; 16],
            view_block: None,
            editable: true,
            page_origin: String::new(),
            host_palette: false,
        }),
    }
}

fn screens() -> Vec<ScreenRequest> {
    vec![ScreenRequest {
        screen: ScreenId(1),
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: be_sdk_api::Vec2 {
                x: WIDTH as f32,
                y: HEIGHT as f32,
            },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: WIDTH,
            pixel_height: HEIGHT,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        docked: false,
        anchor_space: None,
        fit: false,
        origin: None,
        view_frame: None,
    }]
}

fn painted(device: &wgpu::Device, queue: &wgpu::Queue, mut app: App, editor: [u8; 16]) -> Vec<u8> {
    let mut session = Session::new();
    app.start().expect("the app starts");
    session.hear(&mut app);
    let _editor = Editor::new(&mut session.connection, opening(editor));
    app::screens(&mut session.connection, screens());
    session.step(&mut app);
    session.draw = Some(app::draw(&mut session.connection, 0, 0, true).op());
    session.step(&mut app);
    session.step(&mut app);
    assert!(
        session.drawn,
        "the app answered the draw in the step after the one that laid it out"
    );
    assert!(
        app.take_presented().contains(&SURFACE),
        "the app presented its surface"
    );
    let shown = app
        .presented_surface(SURFACE)
        .expect("the app asked for a surface");
    let pixels = read_back(device, queue, &shown.texture, shown.size);
    app.stop();
    pixels
}

/// The pixels of the canvas `(width, height)` at `texture`'s top left.
fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
) -> Vec<u8> {
    let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the device never finished the copy");
    let mapped = readback.slice(..).get_mapped_range().unwrap();
    mapped
        .chunks(row as usize)
        .flat_map(|line| line[..(width * 4) as usize].to_vec())
        .collect()
}
