use std::error::Error;

use be_lib_window_system::platform::Surface;
use beui_core::program::Program;
use beui_platform_web::Web;
use beui_runner::renderer::Loaded;
use be_lib_window_system::app::MainWindow;
use beui_runner::{Launch, Layer, Platform};

pub async fn run_web(
    element_id: &str,
    main_window: MainWindow,
    layers: Vec<Box<dyn Layer>>,
    program: impl Program + 'static,
) -> Result<(), Box<dyn Error>> {
    let launch = Launch {
        main_window,
        context: crate::native::context(),
        program: Box::new(program),
        layers,
    };
    web_platform(element_id).run(launch).await
}

pub fn web_platform(element_id: &str) -> Box<dyn Platform> {
    Box::new(beui_runner::ThroughApp {
        platform: Box::new(Web::new(element_id)),
        load: Box::new(|surface| Box::pin(load_wgpu(surface))),
    })
}

async fn load_wgpu(surface: Surface) -> Result<Loaded, Box<dyn Error>> {
    let Surface::Canvas(canvas) = surface else {
        return Err("the web draws into a canvas".into());
    };
    Ok(Loaded {
        renderer: Box::new(beui_renderer_wgpu::canvas::CanvasSurface::new(canvas).await?),
        fonts: None,
    })
}
