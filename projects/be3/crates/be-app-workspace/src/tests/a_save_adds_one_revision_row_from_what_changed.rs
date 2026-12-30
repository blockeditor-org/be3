use super::*;
use be_sdk_beui::{BlockHistory, Revision, RevisionsPage};
use be_sdk_test::{HostCall, Reply};

type Listing = Reply<Result<RevisionsPage, be_sdk_beui::Failure>>;

/// The last listing asked of `block`, with the sequence it was asked after.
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

fn revision(commit: u8, seconds: i64, current: bool) -> Revision {
    Revision {
        commit: [commit; 32],
        time: 1_800_000_000_000 + seconds * 1_000,
        current,
        name: None,
    }
}

fn row(fixture: &Fixture, commit: u8) -> Option<NodeId> {
    fixture.test.document().find_test_id(&format!(
        "workspace.revision.{}",
        format!("{commit:02x}").repeat(32)
    ))
}

fn saved(fixture: &mut Fixture, block: Uuid, head: u8) {
    fixture.test.set_histories([(
        block,
        BlockHistory {
            head: Some([head; 32]),
            can_undo: true,
            can_redo: false,
            ..Default::default()
        },
    )]);
    fixture.settle();
}

/// A history listed again as a save lands asks after the page it holds and takes only what
/// changed: the new revision gets a row, the one no longer current is relabelled in its own row,
/// a thinned one loses its row, and every other row stays the node it was.
#[test]
fn a_save_adds_one_revision_row_from_what_changed() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 720.0)));
    show(&mut fixture, opened, None);
    fixture.show_history();
    let (request, since) = listing(&mut fixture, opened).expect("the file lists its history");
    assert_eq!(since, None, "a first listing asks for the whole history");
    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 7,
            whole: true,
            revisions: vec![revision(2, 2, true), revision(1, 1, false)],
            removed: Vec::new(),
        }),
    );
    fixture.settle();
    let kept = row(&fixture, 1).expect("the older revision is listed");
    let before = row(&fixture, 2).expect("the current revision is listed");

    saved(&mut fixture, opened, 3);
    let (request, since) = listing(&mut fixture, opened).expect("a save lists the history again");
    assert_eq!(
        since,
        Some(7),
        "listed again, it asks after the page it holds"
    );
    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 8,
            whole: false,
            revisions: vec![revision(3, 3, true), revision(2, 2, false)],
            removed: Vec::new(),
        }),
    );
    fixture.settle();
    assert_eq!(
        row(&fixture, 1),
        Some(kept),
        "an unchanged row stays the node it was"
    );
    assert_eq!(
        row(&fixture, 2),
        Some(before),
        "a relabelled row stays the node it was"
    );
    let says = |commit, words| {
        let document = fixture.test.document();
        let node = row(&fixture, commit).expect("each revision is listed");
        find_text(&document, node, words, Match::Contains).is_some()
    };
    assert!(says(3, "Current"), "the new revision is current");
    assert!(
        !says(2, "Current") && !says(1, "Current"),
        "the others are not"
    );
    let top = |commit| {
        fixture
            .test
            .document()
            .node_rect(row(&fixture, commit).unwrap())
            .unwrap()
            .min
            .y
    };
    assert!(top(3) < top(2) && top(2) < top(1), "newest first");

    saved(&mut fixture, opened, 4);
    let (request, since) = listing(&mut fixture, opened).expect("a save lists the history again");
    assert_eq!(since, Some(8));
    fixture.test.answer(
        request,
        Ok(RevisionsPage {
            sequence: 9,
            whole: false,
            revisions: vec![revision(4, 4, true), revision(3, 3, false)],
            removed: vec![[2; 32]],
        }),
    );
    fixture.settle();
    assert_eq!(row(&fixture, 2), None, "a thinned revision loses its row");
    assert_eq!(row(&fixture, 1), Some(kept));
}
