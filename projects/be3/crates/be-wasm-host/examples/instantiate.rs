use be_sdk_api::EditorInstanceId;
use be_sdk_api::FrameChrome;
use be_sdk_api::FrameSpec;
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

const SCREENS_SURFACE: u32 = 1;
const WIDTH: u32 = 640;
const HEIGHT: u32 = 400;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (Some(path), Some(editor)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: instantiate APP.wasm EDITOR_ID");
        std::process::exit(2);
    };
    let editor = match uuid::Uuid::parse_str(&editor) {
        Ok(editor) => editor.into_bytes(),
        Err(error) => {
            eprintln!("{editor} is not an editor id: {error}");
            std::process::exit(2);
        }
    };
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let host = match Host::new(device, queue) {
        Ok(host) => host,
        Err(error) => {
            eprintln!("host failed: {error}");
            std::process::exit(1);
        }
    };
    let mut app = match host.load(path.as_ref()) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("load failed: {error}");
            std::process::exit(1);
        }
    };
    println!("instantiated");
    let mut session = Session {
        connection: Connection::new(Side::Host),
        draw: None,
        drawn: false,
    };
    check(app.start());
    session.hear("start", &mut app);
    let _editor = Editor::new(&mut session.connection, opening(editor));
    app::screens(&mut session.connection, screens());
    session.step("open", &mut app);
    session.draw = Some(app::draw(&mut session.connection, 0, 0, true).op());
    session.step("draw", &mut app);
    match app.surface(SCREENS_SURFACE) {
        Some((texture, generation)) => println!(
            "surface {SCREENS_SURFACE} is {}x{} at generation {generation}",
            texture.width(),
            texture.height()
        ),
        None => {
            eprintln!("the app never asked for a surface");
            std::process::exit(1);
        }
    }
    if !session.drawn {
        eprintln!("the app never answered the draw with a frame");
        std::process::exit(1);
    }
    if !app.take_presented().contains(&SCREENS_SURFACE) {
        eprintln!("the app never presented its surface");
        std::process::exit(1);
    }
    println!("presented");
    app.stop();
}

struct Session {
    connection: Connection,
    draw: Option<OpId>,
    drawn: bool,
}

impl Session {
    fn step(&mut self, stage: &str, app: &mut App) {
        app.deliver(self.connection.take_outbound());
        check(app.step());
        self.hear(stage, app);
    }

    fn hear(&mut self, stage: &str, app: &mut App) {
        let outbound = app.take_outbound();
        println!("{stage} sent {} item(s)", outbound.len());
        for item in outbound {
            if let Err(error) = self.connection.receive(&item) {
                println!("  undecodable: {error}");
            }
        }
        let mut answered = false;
        while let Some(event) = self.connection.next_event() {
            match event {
                Incoming::Started(started) if Call::accepts(&started) => {
                    match Call::accept(&mut self.connection, started) {
                        Some(Call::Connect { reply, hello }) => {
                            println!("  connect from {}", hello.app.id);
                            reply.send(&mut self.connection, &accepted());
                            answered = true;
                        }
                        Some(call) => println!("  {call:?}"),
                        None => {}
                    }
                }
                Incoming::Completed { op, outcome } if Some(op) == self.draw => {
                    self.drawn = matches!(outcome, Outcome::Ok(_));
                    println!(
                        "  a frame, {}",
                        if self.drawn { "drawn" } else { "refused" }
                    );
                }
                event => println!("  {event:?}"),
            }
        }
        if answered {
            self.step(stage, app);
        }
    }
}

fn check(outcome: Result<(), String>) {
    if let Err(error) = outcome {
        eprintln!("the app failed: {error}");
        std::process::exit(1);
    }
}

fn accepted() -> HelloAccepted {
    HelloAccepted {
        host_name: "instantiate".to_owned(),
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
            page_origin: String::new(),
            host_palette: false,
        }),
        context: be_sdk_api::EditorContext {
            editable: true,
            ..be_sdk_api::EditorContext::default()
        },
    }
}

fn metrics() -> ViewportMetrics {
    ViewportMetrics {
        logical: be_sdk_api::Vec2 {
            x: WIDTH as f32,
            y: HEIGHT as f32,
        },
        visible: be_sdk_api::Pos2::ZERO,
        pixel_width: WIDTH,
        pixel_height: HEIGHT,
        scale_factor: 1.0,
        raster: 1.0,
    }
}

fn screens() -> Vec<ScreenRequest> {
    vec![
        ScreenRequest {
            screen: ScreenId(1),
            instance: EditorInstanceId(1),
            view: ViewId::MAIN,
            placement: ViewPlacement::Parent(ParentView::Main),
            frame: Some(FrameSpec {
                chrome: FrameChrome::Drawn,
                content: None,
                top_bar: be_sdk_api::TopBar::Hidden,
                dialog: None,
                anchor: None,
                phone: false,
            }),
            metrics: metrics(),
            windows: false,
            host_place: None,
            origin: None,
            docked: false,
            anchor_space: None,
            fit: false,
            shown: be_sdk_api::EditorShown::default(),
        },
        ScreenRequest {
            screen: ScreenId(2),
            instance: EditorInstanceId(1),
            view: ViewId::PREVIEW,
            placement: ViewPlacement::Parent(ParentView::Preview),
            frame: None,
            metrics: metrics(),
            windows: false,
            host_place: None,
            origin: None,
            docked: false,
            anchor_space: None,
            fit: false,
            shown: be_sdk_api::EditorShown::default(),
        },
    ]
}
