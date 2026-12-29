use super::*;
use crate::dock::DockMode;
use beui::input::{BackEdge, BackGesture};

/// The nodes from `node` down to `to`, last first.
fn way_to(document: &Document, node: NodeId, to: NodeId) -> Option<Vec<NodeId>> {
    if node == to {
        return Some(vec![node]);
    }
    let mut children = document.children(node).into_iter();
    let mut way = children.find_map(|child| way_to(document, child, to))?;
    way.push(node);
    Some(way)
}

#[test]
fn a_joined_docks_bar_stays_with_the_page_that_slides_away_until_it_is_gone() {
    let _root = crate::reactive::RootScope::new();
    let (document, layers) = layered_dock(None);
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.frames_to_settle();
    assert_eq!(layers.outer.mode().get_untracked(), DockMode::Stacked);
    layers.inner.show(&20);
    harness.frames_to_settle();
    layers.inner.open_from(&21, &20);
    harness.frames_to_settle();
    harness.frame(vec![
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        }),
        Input::Back(BackGesture::Progressed(0.5)),
    ]);
    harness.frame(vec![Input::Back(BackGesture::Progressed(1.0))]);

    let around = |harness: &Harness, name: &str| {
        let root = harness.document().root().expect("the document has a root");
        way_to(harness.document(), root, harness.find(name)).expect("it is in the document")
    };
    let shared = |harness: &Harness, one: &str, other: &str| {
        let (one, other) = (around(harness, one), around(harness, other));
        let pairs = one.iter().rev().zip(other.iter().rev());
        pairs.take_while(|(one, other)| one == other).count()
    };
    for bar in ["bar.middle", "bar.inner"] {
        assert!(
            shared(&harness, bar, "content.21") > shared(&harness, bar, "content.20"),
            "{bar} is in the page shown, not in the one beneath it"
        );
    }

    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    harness.frames_to_settle();
    assert!(harness.document().find_test_id("content.21").is_none());
    for bar in ["bar.middle", "bar.inner"] {
        assert!(
            harness.document().find_test_id(bar).is_some(),
            "{bar} is in the page gone back to"
        );
    }
}
