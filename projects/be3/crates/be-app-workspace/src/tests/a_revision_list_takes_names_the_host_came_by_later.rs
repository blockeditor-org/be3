use super::*;
use be_sdk_beui::{BlockHistory, Revision, RevisionsPage};
use be_sdk_test::HostCall;

/// The host lists a version before it read its name, and says once it did
/// (`BlockHistory::versions_read`), with no save made: the list asks for what changed, and the row
/// takes the name.
#[test]
fn a_revision_list_takes_names_the_host_came_by_later() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    fixture.show_history();
    for (sequence, name) in [(7, None), (8, Some("Before restoring".to_owned()))] {
        let asked = fixture.test.take_requests().into_iter().rev();
        let request = asked
            .into_iter()
            .find_map(|call| match call {
                HostCall::ListRevisions { reply, since, .. } => {
                    assert_eq!(since, (sequence == 8).then_some(7));
                    Some(reply)
                }
                _ => None,
            })
            .expect("the file lists its history");
        let named = name.is_some();
        fixture.test.answer(
            request,
            Ok(RevisionsPage {
                sequence,
                whole: !named,
                revisions: vec![Revision {
                    commit: [1; 32],
                    time: 1_800_000_000_000,
                    current: false,
                    name,
                }],
                removed: Vec::new(),
            }),
        );
        fixture.settle();
        let document = fixture.test.document();
        let row = document
            .find_test_id(&format!("workspace.revision.{}", "01".repeat(32)))
            .expect("the version is a row");
        let shown = find_text(&document, row, "Before restoring", Match::Contains);
        assert_eq!(shown.is_some(), named);
        drop(document);
        fixture.test.set_histories([(
            opened,
            BlockHistory {
                versions_read: 1,
                ..Default::default()
            },
        )]);
        fixture.settle();
    }
}
