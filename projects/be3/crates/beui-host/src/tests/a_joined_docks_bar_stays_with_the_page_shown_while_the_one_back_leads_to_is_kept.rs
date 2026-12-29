use super::*;
use crate::dock::DockMode;

/// The page that back leads to is built beneath the one shown, and a bar around their whole dock is
/// around both.
#[test]
fn a_joined_docks_bar_stays_with_the_page_shown_while_the_one_back_leads_to_is_kept() {
    let _root = crate::reactive::RootScope::new();
    let (document, layers) = layered_dock(None);
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.frames_to_settle();
    assert_eq!(layers.outer.mode().get_untracked(), DockMode::Stacked);
    layers.inner.show(&20);
    harness.frames_to_settle();
    layers.inner.open_from(&21, &20);
    harness.frames_to_settle();

    let around = |harness: &Harness, name: &str| {
        let document = harness.document();
        let mut around = Vec::new();
        let mut at = Some(harness.find(name));
        while let Some(node) = at {
            around.push(node);
            at = document.parent(node);
        }
        around.reverse();
        around
    };
    let shared = |harness: &Harness, one: &str, other: &str| {
        let (one, other) = (around(harness, one), around(harness, other));
        let pairs = one.iter().zip(&other);
        pairs.take_while(|(one, other)| one == other).count()
    };
    for bar in ["bar.middle", "bar.inner"] {
        assert!(
            shared(&harness, bar, "content.21") > shared(&harness, bar, "content.20"),
            "{bar} is in the page shown, not in the one beneath it"
        );
    }
}
