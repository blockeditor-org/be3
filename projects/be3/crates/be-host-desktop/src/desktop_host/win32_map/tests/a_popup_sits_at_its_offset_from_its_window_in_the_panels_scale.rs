use super::*;

#[test]
fn a_popup_sits_at_its_offset_from_its_window_in_the_panels_scale() {
    let frame = Rect::new(100, 200, 900, 800);
    let menu = Rect::new(80, 300, 280, 700);
    let panel = Vec2::new(400.0, 300.0);
    assert_eq!(
        popup_rect(frame, menu, panel),
        be_sdk_api::Rect::from_min_size(Pos2::new(-10.0, 50.0), Vec2::new(100.0, 200.0))
    );
    assert_eq!(
        popup_point(frame, menu, Vec2::new(100.0, 200.0), Pos2::new(50.0, 100.0)),
        Point::new(80, 300)
    );
    assert_eq!(popup_rect(Rect::default(), menu, panel).size(), Vec2::ZERO);

    let entry = Entry {
        popups: vec![be_host_win32::Popup {
            handle: be_host_win32::Handle(9),
            frame: menu,
        }],
        ..window(2, frame)
    };
    let clicked = |x, y| clicked_point(&entry, panel, Pos2::new(x, y));
    assert_eq!(
        clicked(-5.0, 60.0),
        Some(Point::new(-10, 120)),
        "a click on a popup past its window's edge is the popup's"
    );
    assert_eq!(clicked(200.0, 60.0), Some(Point::new(400, 120)));
    assert_eq!(clicked(-5.0, 10.0), None, "on neither");
}
