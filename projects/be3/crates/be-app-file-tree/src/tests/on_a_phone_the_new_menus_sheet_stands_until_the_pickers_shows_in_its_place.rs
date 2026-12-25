use be_sdk_beui::ChildContent;
use be_sdk_beui::beui::TouchPhase;

use super::*;

/// The picker is another app's, which takes a while to show: the menu's sheet stands where it was
/// until then, and the picker's goes on from there.
#[test]
fn on_a_phone_the_new_menus_sheet_stands_until_the_pickers_shows_in_its_place() {
    let mut fixture = phone();
    containers_hold_blocks(&mut fixture);
    my_files(&mut fixture, Vec::new());
    fixture.settle();
    tap(&mut fixture, "file-tree.new");
    fixture.test.settle();
    let handle = |fixture: &Fixture| {
        (fixture.test.shown("sheet.handle")).then(|| fixture.test.rect_of("sheet.handle"))
    };
    let sheet = handle(&fixture).expect("the menu is a sheet");
    let bottom = fixture.test.size().y;

    fixture.test.click(format!("file-tree.new-in.{MY_FILES}"));
    fixture.settle();
    fixture.test.settle();
    let picker = fixture.test.every_child();
    let [picker] = &picker[..] else {
        panic!("it opens the picker: {picker:?}");
    };
    assert!(matches!(picker.content, ChildContent::Picker { .. }));
    let stands = picker.stands;
    let picker = picker.child;
    assert_eq!(
        handle(&fixture),
        Some(sheet),
        "the menu's sheet stands while the picker opens"
    );
    assert!(
        (stands as f32 - (bottom - sheet.top())).abs() <= 12.0,
        "and the picker is told how high: {stands} of {}",
        bottom - sheet.top()
    );

    // The picker's app runs, and has yet to hear the name of the place it adds to.
    fixture.test.report_child(picker, |_| {});
    fixture.settle();
    assert_eq!(handle(&fixture), Some(sheet), "nor before its own shows");
    // Nor does a tap on what the sheet covers land there, which would open the menu again.
    tap(&mut fixture, "file-tree.new");

    fixture.test.report_child(picker, |status| {
        status.state.intrinsic = Some(be_sdk_beui::beui::vec2(390.0, 300.0));
    });
    fixture.settle();
    assert_eq!(
        handle(&fixture),
        None,
        "it goes at once as the picker shows"
    );
}

fn tap(fixture: &mut Fixture, id: &str) {
    let at = fixture.test.rect_of(id).center();
    fixture.test.fingers(TouchPhase::Start, &[(1, at)]);
    fixture.test.fingers(TouchPhase::End, &[(1, at)]);
    fixture.settle();
}
