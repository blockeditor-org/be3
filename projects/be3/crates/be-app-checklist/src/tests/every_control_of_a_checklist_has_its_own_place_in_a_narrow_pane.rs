use be_sdk_beui::beui::Vec2;

use super::*;

#[test]
fn every_control_of_a_checklist_has_its_own_place_in_a_narrow_pane() {
    let mut checklist = Harness::new(&[("buy milk", true), ("wash the car", false)]);
    checklist.place(Vec2::new(280.0, 480.0), 1.0);
    checklist.run();

    let controls = [
        "checklist.filter.all",
        "checklist.filter.open",
        "checklist.filter.done",
        "checklist.clear-done",
    ];
    let rects = controls.map(|control| checklist.editor.rect_of(control));
    for (index, rect) in rects.iter().enumerate() {
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 280.0,
            "{} is inside the pane: {rect:?}",
            controls[index]
        );
        for (other, over) in rects.iter().enumerate().skip(index + 1) {
            assert!(
                !rect.intersects(*over),
                "{} is clear of {}: {rect:?} {over:?}",
                controls[index],
                controls[other]
            );
        }
    }
    checklist.snapshot("every_control_of_a_checklist_has_its_own_place_in_a_narrow_pane");
}
