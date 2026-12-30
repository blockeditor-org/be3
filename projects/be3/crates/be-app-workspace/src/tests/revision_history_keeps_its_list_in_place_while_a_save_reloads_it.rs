use super::*;
use be_sdk_beui::{BlockHistory, Revision};
use be_sdk_test::{HostCall, Reply};

fn listing(
    fixture: &mut Fixture,
    block: Uuid,
) -> Option<Reply<Result<be_sdk_beui::RevisionsPage, be_sdk_beui::Failure>>> {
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
}

fn button(fixture: &Fixture, commit: u8) -> Rect {
    let document = fixture.test.document();
    let node = document
        .find_test_id(&format!(
            "workspace.revision.{}",
            format!("{commit:02x}").repeat(32)
        ))
        .expect("the revision is listed");
    document.node_rect(node).expect("the revision is laid out")
}

#[test]
fn revision_history_keeps_its_list_in_place_while_a_save_reloads_it() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    fixture.show_history();
    let request = listing(&mut fixture, opened).expect("the active file requests its history");
    fixture.test.answer(
        request,
        Ok(whole(vec![Revision {
            commit: [1; 32],
            time: 1_800_000_000_000,
            current: true,
            name: None,
        }])),
    );
    fixture.settle();
    let listed = button(&fixture, 1);

    fixture.test.set_histories([(
        opened,
        BlockHistory {
            head: Some([2; 32]),
            can_undo: true,
            can_redo: false,
            ..Default::default()
        },
    )]);
    fixture.settle();
    let request = listing(&mut fixture, opened).expect("a save lists the history again");
    assert!(!fixture.says("Loading revisions"));
    assert_eq!(button(&fixture, 1), listed);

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
                name: None,
            },
        ])),
    );
    fixture.settle();
    assert_eq!(button(&fixture, 2), listed);
}
