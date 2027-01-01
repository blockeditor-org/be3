use super::*;

#[test]
fn the_windows_page_floats_its_windows_where_nothing_opens_any() {
    let mut test = alone(WIDE, Page::Windows);
    test.click("demo.windows.open");
    settle(&mut test);
    test.snapshot("the_windows_page_with_a_window_floating_in_it");
}
