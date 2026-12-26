use super::*;

/// A canvas and a checklist in one tab beside a text: Ctrl+PageDown goes between the two and Ctrl+Tab
/// between the tabs, from an app's own view, and a restart brings the tab back with both.
#[test]
fn a_tab_of_two_documents_is_back_after_a_restart() {
    let mut host = HostTest::start(Options::default());
    for app in ["Canvas", "Checklist", "Text"] {
        add_to_my_files(&mut host, app);
        host.wait(&format!("Tab \"{app}\" selected"));
    }
    host.run(&["click", "Tab \"Canvas\"", "right"]);
    host.click("MenuItem \"Add next tab to this tab\"");
    host.wait("Tab \"Checklist +1\" selected");
    host.key("ctrl+PageDown");
    host.wait("Tab \"Canvas +1\" selected");
    host.key("ctrl+Tab");
    host.wait("Tab \"Text\" selected");
    host.click("#text.surface");
    host.type_text("one");
    host.wait("MultilineTextInput value=\"one\" focused");
    host.key("ctrl+Tab");
    host.wait("Tab \"Canvas +1\" selected");
    host.run(&["settle"]);

    host.restart();
    host.wait("Tab \"one\"");
    host.wait("Tab \"Canvas +1\" selected");
    host.wait("#infinite-canvas.canvas");
    host.click("Tab \"Checklist\"");
    host.wait("Tab \"Checklist +1\" selected");
    host.close();
}
