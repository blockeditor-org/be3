use super::*;

/// An app a person ends in Running Apps stays closed at once: the tab it
/// showed something in says it was ended, with a button to open that again, and nothing comes back
/// by itself. No toast says it too.
#[test]
fn an_app_ended_from_running_apps_stays_closed_until_it_is_opened_again() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    host.wait("#checklist.add");
    end(&mut host, "be3.checklist");
    host.wait("Checklist was ended");
    host.snapshot("an_app_ended_from_running_apps_says_so_in_its_tab");
    host.click("#editor.child.reopen");
    host.wait("#checklist.add");
    host.close();
}

fn end(host: &mut HostTest, app: &str) {
    files_does(host, "host-menu");
    host.click("#host.menu.panel.Apps");
    let end = format!("#debug.apps.kill.{app}");
    host.wait(&end);
    host.run(&["settle"]);
    host.click(&end);
    host.gone(&end);
    host.pause(1_000);
    assert!(!host.tree().contains("Alert "), "no toast says it too");
    host.click("#dock.panel.Apps.close");
    host.run(&["settle"]);
}
