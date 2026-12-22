use super::*;

use be_type_example_counter::CounterContent;

/// An editor open on a block whose access falls to Join is closed at the app and opened again
/// as a Join member (`opening-kind.join`), given no content; once the access rises again it is
/// closed and opened as an ordinary editor, its content attached again
/// (projects/be3/guides/apps/host_services.md, "Host components"). Each change opens it once.
#[test]
fn an_editor_whose_access_crosses_join_opens_again_as_the_other_kind() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, _) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    assert_eq!(editor.lifecycle(), ["open"]);
    let served = |editor: &Editor| {
        let entry = &editor.forwarded.serving.blocks[&editor.instance];
        (entry.joined, entry.content.is_some())
    };
    assert_eq!(
        served(&editor),
        (false, true),
        "an editor holds its content"
    );

    let said = be_sdk_api::EditorState {
        presents: true,
        ..Default::default()
    };
    let held = |editor: &Editor| editor.forwarded.said(editor.instance).cloned();
    editor.forwarded.report(editor.instance, said.clone());
    assert_eq!(held(&editor), Some(said));

    be_host_stack::set_access_seen(block, be_block_graph::Access::Join);
    assert_eq!(
        editor.lifecycle(),
        ["close", "open"],
        "closed, then opened once again"
    );
    assert_eq!(
        served(&editor),
        (true, false),
        "opened as a Join member, which holds no content"
    );
    assert_eq!(
        held(&editor),
        Some(be_sdk_api::EditorState::default()),
        "what the editor before said of itself is forgotten"
    );
    assert!(
        editor.lifecycle().is_empty(),
        "nothing more while the access stays"
    );

    be_host_stack::set_access_seen(block, be_block_graph::Access::Manage);
    assert_eq!(
        editor.lifecycle(),
        ["close", "open"],
        "closed, then opened once again"
    );
    assert_eq!(
        served(&editor),
        (false, true),
        "opened as an editor, its content attached again"
    );
}
