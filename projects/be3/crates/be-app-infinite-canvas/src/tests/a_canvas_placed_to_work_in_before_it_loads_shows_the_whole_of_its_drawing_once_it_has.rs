use super::*;
use be_sdk_beui::beui::{Pos2, Rect};

/// As a presentation places its slides, which take its frame from the start.
#[test]
fn a_canvas_placed_to_work_in_before_it_loads_shows_the_whole_of_its_drawing_once_it_has() {
    let far = placed(1, CanvasShape::Rectangle, CanvasPoint::new(900.0, 700.0));
    let host = Host::default();
    host.set_editable(true);
    let mut editor = BeuiTest::<CanvasRoot>::new(be_sdk_beui::testing::open(&host, Uuid::new_v4()));
    let place = Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 240.0));
    editor.set_size(place.size());
    editor.place_in(place, FrameChrome::Drawn);
    editor.run();

    let canvas = Canvas::with_entities(vec![far.clone()]);
    editor.hold(None, CanvasContent::new(&canvas));
    editor.run();
    let told = editor.intrinsic_size().expect("it tells its size");
    editor.set_size(told);
    editor.place_in(Rect::from_min_size(place.min, told), FrameChrome::Drawn);
    editor.run();
    let drawn = editor.rect_of(&format!("infinite-canvas.entity.{}", far.id));
    assert_eq!(drawn.center(), place.min + told / 2.0);
}
