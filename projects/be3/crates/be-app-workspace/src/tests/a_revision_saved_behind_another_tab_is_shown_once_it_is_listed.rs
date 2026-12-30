use super::*;
use be_sdk_beui::{BlockHistory, HistoryRequest, Revision};
use be_sdk_test::HostCall;

fn saved(fixture: &mut Fixture, block: Uuid, head: u8) {
    let history = BlockHistory {
        head: Some([head; 32]),
        ..Default::default()
    };
    fixture.test.set_histories([(block, history)]);
    fixture.settle();
}

fn list(fixture: &mut Fixture, block: Uuid, commits: &[u8]) {
    let asked = fixture.test.take_requests().into_iter();
    let mut listings = asked.filter_map(|call| match call {
        HostCall::ListRevisions {
            reply,
            block: asked,
            ..
        } if asked == block => Some(reply),
        _ => None,
    });
    let reply = listings.next_back().expect("the history is listed");
    drop(listings);
    let revisions = commits
        .iter()
        .map(|commit| Revision {
            commit: [*commit; 32],
            time: 1_800_000_000_000 + i64::from(*commit) * 1_000,
            current: Some(commit) == commits.last(),
            name: None,
        })
        .collect();
    fixture.test.answer(reply, Ok(whole(revisions)));
    fixture.settle();
}

/// "Can't undo past here" asks for a commit the rows listed before the tab was hidden lack.
#[test]
fn a_revision_saved_behind_another_tab_is_shown_once_it_is_listed() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    saved(&mut fixture, opened, 1);
    fixture.show_history();
    list(&mut fixture, opened, &[1]);
    show(&mut fixture, Uuid::new_v4(), None);
    saved(&mut fixture, opened, 2);
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::History(HistoryRequest {
            block_id: opened,
            commit: Some([2; 32]),
            from: None,
        }),
    ));
    fixture.settle();
    assert!(
        fixture.test.take_revision_previews().is_empty(),
        "nothing is shown before the commit is listed"
    );
    list(&mut fixture, opened, &[1, 2]);
    let previews = fixture.test.take_revision_previews();
    let commits: Vec<_> = previews.iter().map(|asked| asked.commit).collect();
    assert_eq!(commits, [[2; 32]], "the commit asked for is shown");
}
