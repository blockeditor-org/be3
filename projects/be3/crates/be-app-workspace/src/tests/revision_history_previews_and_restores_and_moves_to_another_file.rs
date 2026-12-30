use super::*;
use be_sdk_beui::{ChildMode, Revision};
use be_sdk_test::{HostCall, Reply};

fn listing(
    fixture: &mut Fixture,
    block: Uuid,
) -> Reply<Result<be_sdk_beui::RevisionsPage, be_sdk_beui::Failure>> {
    fixture
        .test
        .take_requests()
        .into_iter()
        .rev()
        .find_map(|call| match call {
            HostCall::ListRevisions {
                reply,
                block: asked,
                ..
            } if asked == block => Some(reply),
            _ => None,
        })
        .expect("the file asked for lists its history")
}

#[test]
fn revision_history_previews_and_restores_and_moves_to_another_file() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    let asked = fixture.test.take_requests();
    assert!(
        !asked
            .iter()
            .any(|call| matches!(call, HostCall::ListRevisions { .. })),
        "nothing is listed before the history is asked for: {asked:?}"
    );
    fixture.test.set_histories([(
        opened,
        be_sdk_beui::BlockHistory {
            head: Some([2; 32]),
            ..Default::default()
        },
    )]);
    fixture.show_history();
    let mut asked: Vec<_> = fixture
        .test
        .take_requests()
        .into_iter()
        .filter_map(|call| match call {
            HostCall::ListRevisions { reply, .. } => Some(reply),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1, "opening it lists the history once");
    let request = asked.remove(0);
    fixture.test.answer(
        request,
        Ok(whole(vec![
            Revision {
                commit: [2; 32],
                time: 1_800_000_001_000,
                current: true,
                name: None,
            },
            Revision {
                commit: [1; 32],
                time: 1_800_000_000_000,
                current: false,
                name: Some("Before restoring".to_owned()),
            },
        ])),
    );
    fixture.settle();
    assert!(fixture.says("Current"));
    assert!(fixture.says("Before restoring"));
    fixture
        .test
        .snapshot("revision_history_lists_the_active_files_revisions");
    fixture
        .test
        .click(format!("workspace.revision.{}", "01".repeat(32)));
    fixture.settle();
    let request = fixture
        .test
        .take_revision_previews()
        .into_iter()
        .find(|asked| asked.commit == [1; 32])
        .expect("selecting asks for a preview")
        .reply;
    let preview = Uuid::new_v4();
    fixture.test.answer(request, Ok(preview));
    fixture.settle();
    assert!(fixture.shown().contains(&preview));
    assert!(!fixture.shown().contains(&opened));
    assert!(
        fixture
            .test
            .children()
            .iter()
            .any(
                |child| child.content.block_id() == Some(preview)
                    && child.mode == ChildMode::Live
            )
    );
    fixture
        .test
        .snapshot("a_revision_is_previewed_with_restore_and_back_controls");
    fixture.test.click("workspace.revision.restore");
    fixture.settle();
    fixture.test.click("workspace.revision.confirm");
    fixture.settle();
    let request = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::RestoreRevision {
                reply,
                block,
                commit,
            } if block == opened && commit == [1; 32] => Some(reply),
            _ => None,
        })
        .expect("restore names the source block and revision");
    assert!(
        fixture.says("Restoring. What you type now is kept in the version “Before restoring”.")
    );
    fixture.test.answer(
        request,
        Err(be_sdk_beui::Failure::Failed(
            "The server can't be reached.".to_owned(),
        )),
    );
    fixture.settle();
    assert!(
        fixture.shown().contains(&preview),
        "failure preserves the preview"
    );
    assert_eq!(
        fixture.test.take_reported_failures(),
        ["The revision could not be restored. The server can't be reached."],
        "the host says why the restore failed"
    );
    fixture.test.click("workspace.revision.current");
    fixture.settle();
    assert!(fixture.shown().contains(&opened));
    let second = Uuid::new_v4();
    show(&mut fixture, second, None);
    fixture.show_history();
    let request = listing(&mut fixture, second);
    fixture.test.answer(request, Ok(whole(Vec::new())));
    fixture.settle();
    assert!(fixture.says("No saved revisions yet."));
}
