use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::MenuItem;

#[test]
fn a_sheet_on_its_way_out_gives_the_focus_back_at_once() {
    let _root = RootScope::new();
    let (document, [menu]) = toolbar_of(|| {
        [view! {
            <Button
                label="Sort"
                menu={view! {
                    <MenuItem label="By name" />
                }}
            />
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    let row = |harness: &Harness| {
        let document = harness.document();
        find_text(document, document.root()?, "By name", Match::Exact)
    };
    let at = harness.center(menu);
    for round in ["first", "second"] {
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
        harness.settle();
        assert!(row(&harness).is_some(), "a tap opens the {round}");
        let inside = harness.document().input().focused();

        harness.key(Key::Escape, Modifiers::NONE);
        assert!(row(&harness).is_some(), "the {round} is on its way out");
        let back = harness.document().input().focused();
        assert!(
            back != inside && harness.document().focus_is_within(menu),
            "the {round} gives the focus back as it begins to go"
        );
        harness.settle();
        assert_eq!(
            harness.document().input().focused(),
            back,
            "and it stays there"
        );
    }
}
