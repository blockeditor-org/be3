use super::*;

/// The row it was opened from is still pressed beneath it.
#[test]
fn a_menu_page_halfway_into_a_sheet_lies_over_the_dimmed_menu() {
    let mut test = menu_in_a_sheet();
    tap_on(&mut test, "demo.new.location");
    let half = test.size().x / 2.0;
    for _ in 0..200 {
        if test.rect_of("demo.new.location.back").left() <= half {
            break;
        }
        test.frame(Vec::new());
    }
    test.snapshot("a_menu_page_halfway_into_a_sheet");
}
