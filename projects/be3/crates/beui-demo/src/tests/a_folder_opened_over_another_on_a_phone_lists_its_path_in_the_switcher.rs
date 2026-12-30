use super::*;

#[test]
fn a_folder_opened_over_another_on_a_phone_lists_its_path_in_the_switcher() {
    let mut test = demo(PHONE);
    open(&mut test, Page::DockPages);
    for test_id in ["pages.folder.1", "pages.folder.3", "dock.switch"] {
        test.click(test_id);
        test.settle();
    }
    test.snapshot("a_folder_over_another_in_the_switcher");
    test.click("dock.switcher.place.0");
    test.settle();
    assert!(test.shown("pages.folder.2"), "it goes back to the first");
}
