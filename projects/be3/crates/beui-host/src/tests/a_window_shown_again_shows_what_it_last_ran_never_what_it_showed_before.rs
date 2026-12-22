use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::native::testing::Showing;
use be_lib_texture_readback::Alpha;
use be_lib_window_system::app::{App, MainWindow, SafeArea};
use be_lib_window_system::platform::{PlatformHandle, Surface};
use beui_renderer_wgpu::offscreen::{OffscreenSurface, Shows};
use beui_runner::Launch;
use beui_runner::renderer::Loaded;

/// A platform that puts the pictures of the program's window on the screen itself.
struct Shown;

impl PlatformHandle for Shown {
    fn waker(&self) -> Option<Waker> {
        Some(Waker::new(|| {}))
    }

    fn surface(&self, window: crate::WindowId) -> Option<Surface> {
        let (width, height) = self.window_size(window)?;
        Some(Surface::Pictured {
            window,
            width,
            height,
        })
    }

    fn window_size(&self, _window: crate::WindowId) -> Option<(u32, u32)> {
        Some((40, 30))
    }
}

const DESKTOP: Color32 = Color32::from_rgb(255, 0, 0);
const LOCKED: Color32 = Color32::from_rgb(0, 0, 255);

/// With no display plugged in, or the screens off, the platform runs the program without
/// presenting it, so that the session can lock then: once a display shows it again, the first
/// picture it is handed is the lock screen's, at the size of the display that came.
#[test]
fn a_window_shown_again_shows_what_it_last_ran_never_what_it_showed_before() {
    let _root = crate::reactive::RootScope::new();
    let color = create_signal(DESKTOP);
    let document = build_node(move || {
        view! {
            <Frame fill={color} width={64.0} height={48.0} />
        }
    });
    let handed = Rc::<RefCell<Vec<wgpu::Texture>>>::default();
    let pictures = Rc::clone(&handed);
    let gpu = Rc::<RefCell<Option<crate::native::GpuSetup>>>::default();
    let opened = Rc::clone(&gpu);
    let mut app: Box<dyn App> = Box::new(
        Launch {
            main_window: MainWindow::default(),
            context: context(),
            program: Box::new(Showing(document)),
            layers: Vec::new(),
        }
        .app(Box::new(move |_| {
            Box::pin(async move {
                let (instance, _) =
                    beui_renderer_wgpu::present::OpenDevice::default().instance()?;
                let adapter = instance
                    .request_adapter(&wgpu::RequestAdapterOptions::default())
                    .await?;
                let surface = OffscreenSurface::pictured(
                    (instance, adapter),
                    &[c"VK_KHR_swapchain"],
                    wgpu::TextureFormat::Rgba8Unorm,
                    Shows {
                        picture: Box::new(move |_, picture, _| {
                            pictures.borrow_mut().push(picture.clone());
                        }),
                        cursor: |_, _, _| None,
                    },
                )?;
                *opened.borrow_mut() = Some(surface.setup());
                Ok(Loaded {
                    renderer: Box::new(surface),
                    fonts: None,
                })
            })
        })),
    );
    let reports = app.windows()[0].reports.clone();
    let mut platform = Shown;
    app.resumed(&mut platform).expect("the renderer loads");
    let gpu = gpu.take().expect("the renderer opened a device");
    reports.resized(40, 30);
    let frame = |app: &mut Box<dyn App>, platform: &mut Shown| {
        app.frame(platform, SafeArea::default())
            .expect("the program runs, seen or not");
    };
    let shown = || {
        let pictures = std::mem::take(&mut *handed.borrow_mut());
        let read = |picture: &wgpu::Texture| {
            let pixels =
                be_lib_texture_readback::read(&gpu.device, &gpu.queue, picture, Alpha::Opaque);
            let pixels = pixels.expect("the picture reads back");
            let first = [pixels.rgba[0], pixels.rgba[1], pixels.rgba[2]];
            ((pixels.width, pixels.height), first)
        };
        pictures.iter().map(read).collect::<Vec<_>>()
    };
    frame(&mut app, &mut platform);
    app.present();
    assert_eq!(shown(), [((40, 30), [255, 0, 0])]);

    // Its display is unplugged, and the session locks.
    color.set(LOCKED);
    frame(&mut app, &mut platform);
    assert_eq!(shown(), [], "nothing is drawn while none shows it");

    // Another comes: what it last ran is drawn before it runs again.
    app.present();
    assert_eq!(shown(), [((40, 30), [0, 0, 255])]);
    reports.resized(60, 40);
    frame(&mut app, &mut platform);
    app.present();
    assert_eq!(shown(), [((60, 40), [0, 0, 255])]);
}
