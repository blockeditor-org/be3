use super::*;
use crate::root::window::{Glazed, Glazier};
use be_lib_glass::Glass;

#[test]
fn growing_and_shrinking_a_window_keeps_one_picture_for_its_glass() {
    let device = || {
        let surface = OffscreenSurface::new(1, 1, OpenDevice::default());
        let window = beui_host_window::block_on(surface).expect("a GPU makes pictures");
        Glass::new(&window.setup().device, None)
    };
    let glass = device();
    let bytes = |glass: &Glass, size| glass.picture(size).bytes();
    let glazier = Glazier::default();
    let (mut window, mut other) = (Glazed::default(), Glazed::default());
    let sizes: Vec<(u32, u32)> = (2..9).map(|step| (step * 200, step * 150)).collect();
    for size in sizes.iter().chain(sizes.iter().rev()) {
        window.take(&glazier, &glass, *size);
        window.shown();
        assert_eq!(glazier.bytes(), bytes(&glass, *size), "at {size:?}");
    }

    // One serves a smaller window too, and while both are drawn each has its own.
    window.take(&glazier, &glass, (1600, 1200));
    window.shown();
    other.take(&glazier, &glass, (300, 200));
    other.shown();
    assert_eq!(glazier.bytes(), bytes(&glass, (1600, 1200)));
    drop(window);
    other.take(&glazier, &glass, (300, 200));
    other.shown();
    assert_eq!(
        glazier.bytes(),
        bytes(&glass, (300, 200)),
        "the larger one closed"
    );

    // None of a device that was lost.
    let anew = device();
    other.take(&glazier, &anew, (300, 200));
    other.shown();
    assert_eq!(glazier.bytes(), bytes(&anew, (300, 200)));
}
