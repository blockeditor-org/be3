use super::*;
use crate::reactive::*;
use crate::styled::*;

/// Rows come and go before the one whose page is open; the keyboard is on that one again.
#[test]
fn a_menu_page_leads_back_to_its_row_wherever_that_is_by_then() {
    let _root = RootScope::new();
    let more = create_signal(false);
    let (document, _) = toolbar_of(|| {
        [view! {
            <Button
                label="Actions"
                @test_id="button"
                menu={view! {
                    <Show value={more}>
                        <unstyled::MenuItem label="New" />
                    </Show>
                    <unstyled::MenuItem label="Copy" />
                    <unstyled::MenuItem label="Move to" page=true @test_id="move">
                        <unstyled::MenuItem label="Home" />
                    </unstyled::MenuItem>
                }}
            />
        }]
    });
    let mut harness = Harness::sized(document, PagedMenu::SCREEN);
    harness.settle();
    harness.tap_on("button");
    harness.settle();
    for there in [true, false] {
        harness.tap_on("move");
        harness.settle();
        more.set(there);
        harness.settle();
        assert!(harness.top_of("move.back").is_some(), "the page stays");
        harness.tap_on("move.back");
        harness.settle();
        let row = harness.find("move");
        assert_eq!(harness.document().input().focused(), Some(row));
    }
}
