use be_lib_window_system::links::Unopened;

use super::*;

const PAGE: &str = "https://downloads.test/";
const TOAST: &str = OTHER_BUILD_TOAST;
/// Forgets all of its organizations but their names.
const FORGETS: &str = "DELETE FROM refs WHERE organization != zeroblob(16)";
const EXPIRED: &str = "AlertDialog \"Session expired\"";
const NOTHING_OPENS: &str = "This app and the server are different versions.";

/// A device whose server was updated before it goes on with what it has, says once that it must be
/// updated to sync, and says so in its menu, both with the page the update is on. One with nothing
/// of its own to open says so in its place.
#[test]
fn a_server_of_another_build_is_said_with_the_update_to_get() {
    let server = server();
    // This build, as deployed: it names its server and the page of its downloads.
    let build = be_lib_build_id::bundle_file(be_lib_build_id::FILE).expect("the test's bundle");
    let build = std::fs::read_to_string(build).expect("the bundle names its build");
    let mut build = be_lib_build_id::Metadata::parse(&build).expect("the build reads");
    build.downloads = Some(PAGE.to_owned());
    build.default_server = Some(be_lib_build_id::DefaultServer {
        name: "The server".to_owned(),
        api_url: server.url(),
        auth_url: server.url(),
    });
    let build = build.for_be().into_bytes();
    be_host_shipped::use_assets(move |path| match path {
        be_lib_build_id::FILE => Ok(build.clone()),
        _ => std::fs::read(be_lib_build_id::bundle_file(path)?).map_err(|error| error.to_string()),
    });

    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    host.synced();
    host.served_by_another_build(true);
    host.wait_still(TOAST);
    host.crop(TOAST);
    host.snapshot("a_server_of_another_build_is_said_in_a_toast");
    host.click(&format!("{TOAST}.action.update"));
    assert_eq!(host.run(&["opened"]), format!("{PAGE}\n"));
    host.click(&format!("{TOAST}.dismiss"));
    host.gone(TOAST);
    // It slides off.
    host.pause(300);

    host.click("#text.surface");
    host.type_text(" for soup");
    host.run(&["settle"]);
    files_does(&mut host, "host-menu");
    host.wait("#host.menu.update");
    host.wait("changes waiting to sync");
    host.crop("#host-menu.child");
    host.snapshot("a_server_of_another_build_is_said_in_the_menu");
    host.click("#host.menu.update");
    assert_eq!(host.run(&["opened"]), format!("{PAGE}\n{PAGE}\n"));

    // A browser that blocks the tab has it opened from a press of its own.
    host.open_no_link(Some(Unopened::Blocked));
    files_does(&mut host, "host-menu");
    host.click("#host.menu.update");
    host.wait_still("Button \"Open\"");
    host.open_no_link(None);
    host.click("Button \"Open\"");
    host.gone("Button \"Open\"");
    assert_eq!(host.run(&["opened"]).lines().count(), 4);

    // Adding an account there says so too, in a window of either width.
    ways_to_an_account(&mut host);
    host.click("#welcome.sign-in");
    host.wait("Button \"Get the update\"");
    host.crop("#root");
    host.snapshot("a_server_of_another_build_takes_no_account_and_offers_the_update");
    host.run(&["resize", "390x760"]);
    host.crop("#root");
    host.snapshot("a_server_of_another_build_takes_no_account_in_a_narrow_window");
    host.run(&["resize", "1100x720"]);
    host.run(&["back"]);
    host.run(&["back"]);
    host.click("#account.open.Dev");
    host.wait("#file-tree.search");

    host.served_by_another_build(false);
    host.synced();
    files_does(&mut host, "host-menu");
    host.wait("#host.menu.status");
    assert!(!host.shown("#host.menu.update"), "it syncs again");
    host.key("Escape");

    // So does signing in again to an account whose sign-in ended.
    server.end_sessions(&dev);
    host.wait(EXPIRED);
    host.served_by_another_build(true);
    host.click("Button \"Continue in browser\"");
    host.wait("Button \"Get the update\"");
    host.crop(EXPIRED);
    host.snapshot("a_server_of_another_build_signs_nobody_in_again_and_offers_the_update");
    host.click("Button \"Not now\"");
    host.gone(EXPIRED);

    host.restart_over("be-refs.sqlite3", FORGETS, NOTHING_OPENS);
    host.gone(TOAST);
    host.crop("#root");
    host.snapshot("a_server_of_another_build_with_nothing_to_open_offers_the_update");
    host.close();
}
