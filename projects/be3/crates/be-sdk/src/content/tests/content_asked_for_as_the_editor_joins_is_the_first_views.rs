use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use uuid::Uuid;

use super::*;

/// The blocks `host` asks the content of, and the presence it shows, in the order they go.
fn said(host: &EditorHost) -> Vec<(Option<Uuid>, &'static str)> {
    let mut said = Vec::new();
    host.take_outgoing(|block, message| {
        said.push((
            block,
            match message {
                FromEditor::Resend => "asks",
                FromEditor::ShowPresence { .. } => "shows",
                _ => "another",
            },
        ));
        None
    });
    said
}

/// A replica answers whatever joins an editor with the content, so an instance that shows
/// itself in its own block before a view reads it asks for the content once, and loads it once. A
/// view that comes once the answer was let go of, beside another or after it, asks for its own.
#[test]
fn content_asked_for_as_the_editor_joins_is_the_first_views() {
    let mut content = ChecklistContent::default();
    content.apply(&Checklist::add("milk").1);
    let content = HostContent::of(&content);
    let kind = Uuid::from_u128(1);
    let answer = |host: &EditorHost| {
        host.receive_from_replica(None, ToEditor::Snapshot(content.clone().snapshot()));
    };
    let view = |host: &EditorHost| LiveContent::<ChecklistContent>::new(host.clone(), None);

    let host = EditorHost::default();
    host.show_presence(None, kind, Some(vec![1]));
    assert_eq!(said(&host), [(None, "asks"), (None, "shows")]);
    let first = view(&host);
    assert_eq!(said(&host), []);
    answer(&host);
    first.pump();
    assert_eq!(first.snapshots(), 1);
    host.show_presence(None, kind, None);
    assert_eq!(said(&host), [(None, "shows")]);

    let beside = view(&host);
    assert_eq!(said(&host), [(None, "asks")]);
    drop((first, beside));

    let after = view(&host);
    assert_eq!(said(&host), [(None, "asks")]);
    answer(&host);
    after.pump();
    assert_eq!(after.snapshots(), 1);

    // The answer came before anybody read the block.
    let host = EditorHost::default();
    host.show_presence(None, kind, Some(vec![1]));
    said(&host);
    answer(&host);
    let late = view(&host);
    assert_eq!(said(&host), [(None, "asks")]);
    answer(&host);
    late.pump();
    assert_eq!(late.snapshots(), 1);
}
