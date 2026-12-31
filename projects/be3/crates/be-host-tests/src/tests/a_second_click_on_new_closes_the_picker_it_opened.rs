use super::*;

#[test]
fn a_second_click_on_new_closes_the_picker_it_opened() {
    let mut host = HostTest::start(Options::default());
    host.click("TreeItem \"My files\"");
    let new = "#workspace.files.pin.child.file-tree.new";
    host.click(new);
    host.wait("#picker.search");
    host.click(new);
    assert!(
        !host.shown("#picker.search"),
        "a second click on New closes what it opened rather than closing it and loading it again"
    );
    host.click(new);
    host.wait("#picker.search");
    host.close();
}
