use super::*;

/// The command palette lists the host's own rows after every editor's: its settings, and its theme,
/// which it switches.
#[test]
fn the_palette_lists_the_hosts_own_rows_and_switches_its_theme() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.key("ctrl+shift+p");
    host.wait("#root.palette.search");
    host.type_text("settings");
    host.run(&["settle"]);
    host.wait("#root.palette.item.host/host.settings");
    host.key("ctrl+a");
    host.type_text("theme");
    host.run(&["settle"]);
    host.click("#root.palette.item.host/host.theme");
    host.gone("#root.palette.search");
    host.run(&["settle"]);
    host.snapshot("be_root_the_theme_action_turns_the_host_light");
    host.close();
}
