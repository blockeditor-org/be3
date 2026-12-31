use super::*;

#[test]
fn clicking_away_from_the_add_picker_my_files_opened_closes_it() {
    // Under the root, as a person runs it: in My files, press + New, then click away from the
    // picker it opens. That once overflowed the stack.
    let mut host = HostTest::start(Options::default());
    host.click("TreeItem \"My files\"");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.run(&["click", "1000,650"]);
    host.run(&["settle"]);
    assert!(
        !host.shown("#picker.search"),
        "a press outside the picker closes it"
    );
    host.close();
}
