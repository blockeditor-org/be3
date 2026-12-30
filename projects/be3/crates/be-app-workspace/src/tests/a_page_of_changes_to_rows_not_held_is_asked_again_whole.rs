use super::*;
use be_sdk_beui::{Revision, RevisionsPage};
use be_sdk_test::{HostCall, Reply};

type Listing = Reply<Result<RevisionsPage, be_sdk_beui::Failure>>;

fn listing(fixture: &mut Fixture, block: Uuid) -> Option<(Listing, Option<u64>)> {
    fixture
        .test
        .take_requests()
        .into_iter()
        .rev()
        .find_map(|call| match call {
            HostCall::ListRevisions {
                reply,
                block: asked,
                since,
            } if asked == block => Some((reply, since)),
            _ => None,
        })
}

fn revision(commit: u8, seconds: i64) -> Revision {
    Revision {
        commit: [commit; 32],
        time: 1_800_000_000_000 + seconds * 1_000,
        current: true,
        name: None,
    }
}

fn row(fixture: &Fixture, commit: u8) -> Option<NodeId> {
    fixture.test.document().find_test_id(&format!(
        "workspace.revision.{}",
        format!("{commit:02x}").repeat(32)
    ))
}

/// A page of changes that is not after the rows the panel holds (here, one answering a first
/// listing of another file) is never laid over them: the panel asks again with no `since`, and
/// keeps showing what it holds until the whole page lands.
#[test]
fn a_page_of_changes_to_rows_not_held_is_asked_again_whole() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    fixture.show_history();
    let (request, _) = listing(&mut fixture, opened).expect("the file lists its history");
    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 7,
            whole: true,
            revisions: vec![revision(1, 1)],
            removed: Vec::new(),
        }),
    );
    fixture.settle();
    assert!(row(&fixture, 1).is_some());

    let second = Uuid::new_v4();
    show(&mut fixture, second, None);
    fixture.show_history();
    let (request, since) = listing(&mut fixture, second).expect("the other file lists its history");
    assert_eq!(since, None, "another file's history is asked whole");
    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 8,
            whole: false,
            revisions: vec![revision(2, 2)],
            removed: Vec::new(),
        }),
    );
    fixture.settle();
    let (request, since) = listing(&mut fixture, second).expect("the page is asked again");
    assert_eq!(since, None, "asked again whole");
    assert!(
        row(&fixture, 1).is_some(),
        "the rows held stay until the whole page lands"
    );
    assert!(
        row(&fixture, 2).is_none(),
        "the page of changes was not laid over them"
    );

    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 9,
            whole: true,
            revisions: vec![revision(3, 3), revision(2, 2)],
            removed: Vec::new(),
        }),
    );
    fixture.settle();
    assert!(row(&fixture, 1).is_none());
    assert!(row(&fixture, 2).is_some() && row(&fixture, 3).is_some());
}
