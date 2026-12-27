use std::path::Path;

use super::*;

/// What every file kept for reports holds, the recordings unpacked.
fn kept(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut directories = vec![directory.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("the reports are readable") {
            let path = entry.expect("the reports are readable").path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let bytes = std::fs::read(&path).expect("a file of the reports is readable");
            let logged = directory.ends_with("logs") && path.extension().is_none();
            let bytes = match logged {
                true => be_host_recorder::unpack([bytes]),
                false => bytes,
            };
            files.push((path.display().to_string(), bytes));
        }
    }
    files
}

/// Which files hold `text`, once everything recorded so far is in them.
pub(super) fn holding(host: &HostTest, text: &str) -> Vec<String> {
    host.recordings();
    let mut files = kept(&host.data_dir().join("reports"));
    files.retain(|(_, bytes)| String::from_utf8_lossy(bytes).contains(text));
    files.into_iter().map(|(name, _)| name).collect()
}

fn root(host: &HostTest) -> Option<Vec<u8>> {
    let mut recordings = host.recordings().into_iter();
    Some(recordings.find(|(guest, _)| guest == "root")?.1)
}

/// Pastes `text` into the field that has the keyboard.
pub(super) fn paste(host: &mut HostTest, text: &str) {
    host.run(&["clipboard", text]);
    host.key("ctrl+v");
    host.run(&["settle"]);
}

/// A password typed where it shows as dots, in the root and in an app, leaves what was recorded
/// before the field came; a link pasted where nothing said one would be leaves nothing of the
/// root, of an earlier mark too.
#[test]
fn no_file_of_a_recording_holds_a_secret() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    host.click("#account.custom");
    host.wait("Not recorded: root (a secret)");
    let before = root(&host).expect("what came before it is kept");
    host.click("#account.gateway");
    paste(&mut host, "s3cret of the gateway");
    assert_eq!(
        holding(&host, "s3cret of the gateway"),
        Vec::<String>::new()
    );
    assert_eq!(root(&host).as_ref(), Some(&before), "nothing after it is");

    host.restart();
    host.wait("Tap here when something goes wrong");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-organization");
    host.click("#host.join.link");
    paste(&mut host, "https://be3.example/#invite/pasted");
    let link = "#invite/pasted";
    assert!(!holding(&host, link).is_empty(), "nothing says it is one");
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    host.click("#host.join.open");
    host.run(&["settle"]);
    assert_eq!(holding(&host, link), Vec::<String>::new());
    assert_eq!(root(&host), None, "it held the link as it was pasted");

    host.restart();
    open_beui_demo(&mut host);
    host.click("#demo.catalog.Inputs");
    host.wait("Tab \"Inputs\"");
    host.wait("Not recorded: ");
    host.run(&["scroll", "#demo.keyboard.field", "600"]);
    host.click("TextInput \"Password\"");
    paste(&mut host, "s3cret of the app");
    assert_eq!(holding(&host, "s3cret of the app"), Vec::<String>::new());
    let recordings = host.recordings();
    assert!(recordings.len() > 2, "each is kept up to there");
    host.close();
}
