use super::*;

const FILES_BAR: &str = "#dock.joined:2/files.";
const EDITORS_BAR: &str = "#dock.joined:2/editors.";

#[test]
fn a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    add_to_my_files(&mut host, "Canvas");
    host.key("Enter");
    host.wait("Tab \"Canvas\" selected");
    host.run(&["settle"]);
    let new = format!("{FILES_BAR}pin.child.file-tree.new");
    for pin in [&*new, &format!("{FILES_BAR}pin.")] {
        assert_eq!(host.count(pin), 1, "the Files bar has the files' New alone");
    }
    host.click(&format!("{FILES_BAR}menu"));
    let workspace = format!("{FILES_BAR}menu.child.file-tree.new-workspace");
    host.wait(&workspace);
    for item in ["rename", "palette", "details"] {
        for of in ["", "child."] {
            let entry = format!("{FILES_BAR}menu.{of}editor.{item}");
            assert_eq!(host.count(&entry), 0, "the Files menu has no {item}");
        }
    }
    host.key("Escape");
    host.gone(&workspace);
    // The dev workspace is a local account's, which offers no Share.
    for action in ["undo", "redo"] {
        let canvas = format!("{EDITORS_BAR}pin.editor.{action} ");
        assert_eq!(host.count(&canvas), 1, "the canvas bar has one {action}");
    }
    host.crop("#root.dock");
    host.snapshot("a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions");
    host.click(&format!("{EDITORS_BAR}menu"));
    host.wait(&format!("{EDITORS_BAR}menu.canvas.arrange"));
    for item in ["rename", "palette", "details"] {
        let entry = format!("{EDITORS_BAR}menu.editor.{item} ");
        assert_eq!(host.count(&entry), 1, "the canvas menu has one {item}");
    }
    host.key("Escape");
    host.close();
}
