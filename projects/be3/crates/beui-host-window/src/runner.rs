use std::error::Error;

use be_lib_window_system::platform::{Platform, Surface};
use beui_core::program::Program;
use beui_layer_xr::Link;
use beui_renderer_wgpu::present::OpenDevice;
use beui_renderer_wgpu::window::WindowSurface;
use beui_runner::renderer::{Load, Loaded, Loading};

use be_lib_window_system::app::MainWindow;
use beui_runner::{Layer, Runner};

use crate::{DrawnPlatform, RunOptions};

use beui_runner::environment::{Base, Choice, Stacked};

pub(crate) async fn run_program(
    mut options: RunOptions,
    program: impl Program + 'static,
) -> Result<(), Box<dyn Error>> {
    let mut others = std::mem::take(&mut options.platforms);
    let mut open_device = OpenDevice {
        extensions: options.device_extensions,
        gpu: None,
    };
    let mut natives = vec![NATIVE];
    natives.extend(others.iter().map(|other| other.platform.name()));
    let choice = from_environment(&natives)?;
    let other = match &choice {
        Some(Choice {
            platform: Base::Native(index),
            ..
        }) => index.checked_sub(1),
        _ => None,
    };
    let link = match other {
        None => link(choice.as_ref(), &application_name(&options)),
        Some(index) => {
            if choice
                .as_ref()
                .is_some_and(|choice| choice.layers.contains(&Stacked::Xr))
            {
                eprintln!(
                    "beui: {} cannot show space on a headset",
                    natives[index + 1]
                );
            }
            None
        }
    };
    if let Some(link) = &link {
        open_device = link.open_device(open_device.extensions);
    }
    let program: Box<dyn Program> = match (&choice, options.saved_preferences.clone()) {
        (
            Some(Choice {
                platform: Base::Native(_),
                ..
            })
            | None,
            Some(path),
        ) => Box::new(crate::saved_preferences::SavedPreferences::new(
            program, path,
        )),
        _ => Box::new(program),
    };
    let (DrawnPlatform { platform, load }, layers) = choose_platform(
        choice,
        options.shows_space,
        link,
        open_device.clone(),
        |index| match index.checked_sub(1) {
            Some(other) => others.remove(other),
            None => native_platform(open_device),
        },
    )?;
    #[cfg(not(target_os = "android"))]
    {
        use be_lib_window_system::opened::{Opened, send};
        if !options.opened.is_empty() {
            send(Opened {
                window: Some(beui::WindowId::MAIN),
                with: std::mem::take(&mut options.opened),
            });
        }
        if let Some(instance) = options.instance.take() {
            instance.serve();
        }
    }
    let app = Runner::new(beui_host::native::system_context(), program)
        .main_window(MainWindow {
            size: options.size,
            app_id: options.program_id,
        })
        .layers(layers)
        .load(load);
    platform.run(Box::new(app)).await
}

#[cfg(target_os = "android")]
const NATIVE: &str = "android";
#[cfg(not(target_os = "android"))]
const NATIVE: &str = "winit";

#[cfg(not(target_os = "android"))]
fn from_environment(natives: &[&str]) -> Result<Option<Choice>, Box<dyn Error>> {
    let choice = beui_runner::environment::choose(natives, |name| std::env::var(name).ok())?;
    Ok(Some(choice))
}

#[cfg(target_os = "android")]
fn from_environment(_natives: &[&str]) -> Result<Option<Choice>, Box<dyn Error>> {
    Ok(None)
}

/// Whether `BEUI_LAYERS` asks for space.
pub fn asked_for_space() -> bool {
    std::env::var(beui_runner::environment::LAYERS).is_ok_and(|layers| {
        layers
            .split(',')
            .any(|name| name.trim() == Stacked::Space.name())
    })
}

fn application_name(options: &RunOptions) -> String {
    options
        .program_id
        .clone()
        .or_else(|| {
            let program = std::env::current_exe().ok()?;
            Some(program.file_stem()?.to_str()?.to_owned())
        })
        .unwrap_or_else(|| "beui".to_owned())
}

fn link(choice: Option<&Choice>, application: &str) -> Option<Link> {
    choice
        .is_some_and(|choice| choice.layers.contains(&Stacked::Xr))
        .then(|| Link::new(application))
}

// The platform with the layers stacked over it, which the one caller takes apart at once.
#[allow(clippy::type_complexity)]
fn choose_platform(
    choice: Option<Choice>,
    shows_space: bool,
    link: Option<Link>,
    open_device: OpenDevice,
    native: impl FnOnce(usize) -> DrawnPlatform,
) -> Result<(DrawnPlatform, Vec<Box<dyn Layer>>), Box<dyn Error>> {
    let Some(choice) = choice else {
        return Ok((native(0), Vec::new()));
    };
    let platform = match choice.platform {
        Base::Native(index) => native(index),
        #[cfg(not(target_os = "android"))]
        Base::Headless {
            window,
            screen,
            displays,
            top_levels,
            epaper,
            pinned_clock,
        } => {
            if pinned_clock {
                beui_core::timer::pin_wall_clock(Some((
                    std::time::Instant::now(),
                    beui_core::timer::TEST_WALL_CLOCK,
                )));
            }
            let render = choice.render;
            DrawnPlatform {
                platform: Box::new(be_lib_window_dummy::Dummy {
                    window,
                    screen,
                    displays: be_lib_window_dummy::side_by_side(&displays),
                    top_levels,
                    epaper,
                }),
                load: Box::new(move |surface: Surface| -> Loading {
                    Box::pin(std::future::ready(offscreen(surface, render, open_device)))
                }),
            }
        }
        #[cfg(target_os = "android")]
        Base::Headless { .. } => {
            let _ = open_device;
            native(0)
        }
    };
    let above = beui_runner::environment::drive_taps(&choice.layers);
    let mut taps: Vec<beui_layer_drive::Drive> = match above.is_empty() {
        true => Vec::new(),
        false => {
            let path = std::env::var_os(beui_runner::environment::DRIVE_SOCKET)
                .ok_or("BEUI_LAYERS names drive without BEUI_DRIVE_SOCKET")?;
            let inbox = serve(std::path::Path::new(&path))?;
            let names: Vec<Option<&'static str>> =
                above.iter().map(|layer| layer.map(Stacked::name)).collect();
            let mut taps = beui_layer_drive::Drive::taps(inbox, &names);
            taps.reverse();
            taps
        }
    };
    let mut link = link;
    let layers = choice
        .layers
        .iter()
        .filter(|layer| !(shows_space && **layer == Stacked::Space))
        .filter_map(|layer| stack(*layer, &mut link, &mut taps))
        .collect();
    Ok((platform, layers))
}

fn stack(
    layer: Stacked,
    link: &mut Option<Link>,
    taps: &mut Vec<beui_layer_drive::Drive>,
) -> Option<Box<dyn Layer>> {
    match layer {
        Stacked::Space => Some(Box::new(beui_layer_space::Space::new())),
        Stacked::Xr => {
            let space = beui_layer_space::Space::new();
            Some(match link.take() {
                Some(link) => Box::new(beui_layer_xr::XrSpace::new(space, link)),
                None => Box::new(space),
            })
        }
        Stacked::Drive => Some(Box::new(taps.pop()?)),
    }
}

#[cfg(all(unix, not(target_os = "android")))]
fn serve(path: &std::path::Path) -> Result<beui_layer_drive::Inbox, Box<dyn Error>> {
    use beui_layer_drive::socket;
    let inbox = beui_layer_drive::Inbox::default();
    let served = match std::env::var(beui_runner::environment::DRIVE_LISTENER) {
        Ok(fd) => {
            let fd: std::os::fd::RawFd = fd
                .parse()
                .map_err(|_| format!("BEUI_DRIVE_LISTENER takes a file descriptor, not {fd}"))?;
            // unsafe(ffi)
            let inherited = unsafe {
                <std::os::unix::net::UnixListener as std::os::fd::FromRawFd>::from_raw_fd(fd)
            };
            inherited
                .try_clone()
                .and_then(|listener| socket::serve_on(listener, path, inbox.clone()))
        }
        Err(_) => socket::serve(path, inbox.clone()),
    };
    served.map_err(|error| {
        format!(
            "{}: could not listen on {}: {error}",
            beui_runner::environment::DRIVE_SOCKET,
            path.display()
        )
    })?;
    Ok(inbox)
}

#[cfg(not(all(unix, not(target_os = "android"))))]
fn serve(_path: &std::path::Path) -> Result<beui_layer_drive::Inbox, Box<dyn Error>> {
    Err("BEUI_DRIVE_SOCKET needs a Unix socket, which this platform lacks".into())
}

/// The renderer of the dummy platform's offscreen window: drawing offscreen when `render`,
/// else painting frames it never draws.
#[cfg(not(target_os = "android"))]
fn offscreen(
    surface: Surface,
    render: bool,
    open_device: OpenDevice,
) -> Result<Loaded, Box<dyn Error>> {
    let Surface::Offscreen { width, height } = surface else {
        return Err("the headless platform draws offscreen".into());
    };
    let renderer: Box<dyn beui_runner::renderer::Renderer> = match render {
        true => Box::new(pollster::block_on(
            beui_renderer_wgpu::offscreen::OffscreenSurface::new(width, height, open_device),
        )?),
        false => Box::new(beui_runner::renderer::NoRenderer::new(width, height)),
    };
    Ok(Loaded {
        renderer,
        fonts: None,
    })
}

fn native_platform(open_device: OpenDevice) -> DrawnPlatform {
    let load: Load = Box::new(move |surface: Surface| -> Loading {
        let (Surface::Native(window) | Surface::Leased { window, .. }) = surface else {
            return Box::pin(std::future::ready(Err(
                "a native window draws into a native surface".into(),
            )));
        };
        Box::pin(std::future::ready(
            pollster::block_on(WindowSurface::new(window, open_device)).map(|surface| Loaded {
                renderer: Box::new(surface),
                fonts: None,
            }),
        ))
    });
    #[cfg(target_os = "android")]
    let platform: Box<dyn Platform> = Box::new(beui_platform_android::Android);
    #[cfg(not(target_os = "android"))]
    let platform: Box<dyn Platform> = Box::new(beui_platform_winit::Winit);
    DrawnPlatform { platform, load }
}
