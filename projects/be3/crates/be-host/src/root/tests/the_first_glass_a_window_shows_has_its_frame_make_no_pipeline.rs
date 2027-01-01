use std::cell::RefCell;
use std::rc::Rc;

use super::staged::slab;
use super::*;
use crate::root::window::{Glazed, Glazier, ShownLayers};
use beui::native::{Draw, DrawAt};

/// A sheet's glass is listed before it rises, and all that draws it is made from then on, beside the
/// frames: the one it first shows in has nothing left to make. The window's format isn't glass's
/// own, as on most screens.
#[test]
fn the_first_glass_a_window_shows_has_its_frame_make_no_pipeline() {
    let surface = OffscreenSurface::new(1, 1, OpenDevice::default());
    let window = beui_host_window::block_on(surface).expect("a GPU draws the glass");
    let gpu = window.setup();
    let display = be_wasm_host::Display::pending();
    display.connect(gpu.device.clone(), gpu.queue.clone());

    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 200.0));
    let sheet = |top: f32| {
        let page = Layer {
            fill: Some([30, 60, 90, 255]),
            ..layer(0, 0.0, 200.0)
        };
        let sheet = Rect::from_min_size(pos2(20.0, top), vec2(160.0, 80.0));
        let sheet = Layer {
            clip: sheet.intersect(whole),
            ..slab(&page, 1, sheet)
        };
        let sheet = (sheet, Shown::Glass(Cut::default()));
        vec![(page, Shown::Fill), sheet]
    };
    let layers = Rc::new(RefCell::new(sheet(200.0)));
    let glazed = Rc::new(RefCell::new(Glazed::default()));
    let glazier = Rc::new(Glazier::default());
    let shows = ShownLayers::new(
        Rc::clone(&layers),
        Rc::default(),
        display.clone(),
        Rc::clone(&glazier),
        Rc::clone(&glazed),
    );
    let draw = || {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let at = DrawAt {
            rect: [0.0, 0.0, 200.0, 200.0],
            clip: [0.0, 0.0, 200.0, 200.0],
            damage: whole.into(),
            screen: vec2(200.0, 200.0),
            pixels_per_point: 1.0,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            renderer: 1,
        };
        shows.prepare(&gpu.device, &gpu.queue, &mut encoder, at);
        gpu.queue.submit([encoder.finish()]);
        display.pipelines().expect("it is connected").made
    };

    draw();
    while !glazier.newly_ready() {
        std::thread::yield_now();
    }
    let made = draw();
    assert_eq!(glazed.borrow().drew, (0, 0), "none of it shows yet");
    *layers.borrow_mut() = sheet(100.0);
    shows.moved();
    assert_eq!(draw(), made);
    assert!(glazed.borrow().drew.1 > 0, "its glass is drawn");
}
