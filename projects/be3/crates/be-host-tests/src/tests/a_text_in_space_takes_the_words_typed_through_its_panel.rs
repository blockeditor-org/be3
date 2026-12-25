use super::*;

/// Under `BEUI_LAYERS=space` be-host's window is be-space's, which shows be-root's as a panel in a
/// 3D scene: a press lands where the panel shows what it is on, the keys that follow reach the
/// text through be-root, and the panel shows them.
#[test]
fn a_text_in_space_takes_the_words_typed_through_its_panel() {
    let mut host = HostTest::start(Options {
        gpu: true,
        space: Some(be_host_root::BE_SPACE),
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["settle"]);
    let (_, _, before) = host.shot();
    host.type_text("words from space");
    host.wait("words from space");
    host.run(&["settle"]);
    let (_, _, after) = host.shot();
    assert!(before != after, "the panel shows what was typed");
    host.close();
}
