use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use super::*;
use crate::native::drive::{Drive, Inbox, Reply, ask};
use crate::native::testing::Showing;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};
use be_lib_window_dummy::{Simulation, side_by_side};
use be_lib_window_system::app::{App, SafeArea};
use be_lib_window_system::display::Displays;
use be_lib_window_system::platform::Surface;
use be_lib_window_system::window::WindowSize;
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_runner::Runner;
use beui_runner::renderer::Loaded;

#[test]
fn each_window_of_a_display_is_shot_and_paced_like_the_main_one() {
    let _root = crate::reactive::RootScope::new();
    let first = WindowSize {
        size: vec2(60.0, 30.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: vec2(80.0, 20.0),
        scale: 2.0,
    };
    let displays = Displays::new(side_by_side(&[first, second]));
    let placement = displays.placement("headless-1");
    let beside = WindowId::next();
    let document = build_node(move || {
        view! {
            <Frame fill={Color32::from_rgb(0, 0, 255)} width={60.0} height={30.0}>
                <List spacing=0.0>
                    <Text color=Color32::WHITE>"Main"</Text>
                    <Window
                        id=beside
                        size={vec2(80.0, 20.0)}
                        placement={placement.clone()}
                    >|_: WindowHandle|
                        <Frame fill={Color32::from_rgb(255, 0, 0)} width={80.0} height={20.0}>
                            <Text color=Color32::WHITE>"Beside"</Text>
                        </Frame>
                    </Window>
                </List>
            </Frame>
        }
    });
    let inbox = Inbox::default();
    let runner = Runner::new(context(), Box::new(Showing(document)))
        .layers(vec![Box::new(Drive::new(inbox.clone()))])
        .load(Box::new(move |surface| {
            let Surface::Offscreen { width, height } = surface else {
                panic!("the dummy platform draws offscreen");
            };
            Box::pin(async move {
                let surface = OffscreenSurface::new(width, height, Default::default()).await?;
                Ok(Loaded {
                    renderer: Box::new(surface),
                    fonts: None,
                })
            })
        }));
    let mut app: Box<dyn App> = Box::new(runner);
    let mut platform = Simulation::new(first, None, app.windows()[0].reports.clone());
    platform.show_displays(displays);
    platform.wake_with(Waker::new(|| {}));
    app.resumed(&mut platform).expect("the renderer loads");
    let platform = RefCell::new(platform);
    let app = Rc::new(RefCell::new(app));
    let frame = || {
        let (mut app, mut platform) = (app.borrow_mut(), platform.borrow_mut());
        app.frame(&mut *platform, SafeArea::default());
        platform.place(app.windows());
        app.present();
    };
    for _ in 0..3 {
        frame();
    }

    let shot = |arguments: &[String]| {
        let words = std::iter::once("shot".to_owned()).chain(arguments.iter().cloned());
        let mut answered = std::pin::pin!(ask(&inbox, words.collect()));
        let mut waiting = std::task::Context::from_waker(std::task::Waker::noop());
        for _ in 0..10 {
            frame();
            if let Poll::Ready(reply) = answered.as_mut().poll(&mut waiting) {
                let Reply::Image {
                    width,
                    height,
                    rgba,
                } = reply
                else {
                    panic!("the shot is no image");
                };
                let last = rgba[rgba.len() - 4..rgba.len() - 1].to_vec();
                return ((width, height), last);
            }
        }
        panic!("the shot was never taken");
    };
    let within = ["in".to_owned(), beside.raw().to_string()];
    assert_eq!(shot(&[]), ((60, 30), vec![0, 0, 255]));
    assert_eq!(shot(&within), ((160, 40), vec![255, 0, 0]));
    let part = ["70,10,10,5".to_owned()];
    let part: Vec<String> = part.into_iter().chain(within).collect();
    assert_eq!(
        shot(&part),
        ((20, 10), vec![255, 0, 0]),
        "a part of it is cut out at its own scale"
    );

    let reports: Vec<_> = {
        let app = app.borrow();
        let windows = app.windows().iter();
        windows.map(|window| window.reports.clone()).collect()
    };
    let (slow, fast) = (Duration::from_millis(16), Duration::from_millis(7));
    reports[0].refreshes_every(slow);
    frame();
    assert_eq!(app.borrow().refresh_interval(), Some(slow));
    reports[1].refreshes_every(fast);
    frame();
    assert_eq!(
        app.borrow().refresh_interval(),
        Some(fast),
        "one frame draws both, as often as the faster display shows it"
    );
}
