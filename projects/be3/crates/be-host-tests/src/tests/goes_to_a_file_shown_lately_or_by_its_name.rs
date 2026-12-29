use super::*;

/// Ctrl+K asks where to go: Enter goes back to the file shown before, though its tab is closed, and
/// a name typed goes to the file of it, which is open once.
#[test]
fn goes_to_a_file_shown_lately_or_by_its_name() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.run(&["click", "Tab \"One\"", "right"]);
    host.click("MenuItem \"Close tab\"");
    host.gone("Tab \"One\"");
    host.click("#text.surface");
    host.key("ctrl+k");
    host.wait("Heading \"Recent\"");
    host.run(&["settle"]);
    host.snapshot("the_picker_goes_to_a_file_shown_lately");
    host.key("Enter");
    host.gone("#picker.search");
    host.wait("Tab \"One\" selected");

    host.key("ctrl+k");
    host.wait("#picker.search");
    host.type_text("two");
    host.run(&["settle"]);
    host.key("Enter");
    host.gone("#picker.search");
    host.wait("Tab \"Two\" selected");
    assert_eq!(host.count("Tab \"Two\""), 1, "it shows where it is open");
    host.close();
}
