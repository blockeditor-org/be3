use std::error::Error;

use be_lib_window_system::app::MainWindow;
use be_lib_window_system::platform::{Platform, Surface};
use beui_core::program::Program;
use beui_platform_web::Web;
use beui_runner::renderer::Loaded;
use beui_runner::{Layer, Runner};

pub async fn run_web(
    element_id: &str,
    main_window: MainWindow,
    layers: Vec<Box<dyn Layer>>,
    program: impl Program + 'static,
) -> Result<(), Box<dyn Error>> {
    let app = Runner::new(crate::native::context(), Box::new(program))
        .main_window(main_window)
        .layers(layers)
        .load(Box::new(|surface| Box::pin(load_wgpu(surface))));
    Box::new(Web::new(element_id)).run(Box::new(app)).await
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
