use super::*;
use crate::reactive::*;
use crate::styled::*;

const SCREEN: Vec2 = Vec2::new(390.0, 844.0);

fn tap(harness: &mut Harness, at: Pos2) {
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
}

#[test]
fn a_menu_page_tapped_again_as_it_slides_out_of_a_sheet_comes_back_from_where_it_is() {
    let _root = crate::reactive::RootScope::new();
    let (document, [button]) = toolbar_of(|| {
        [view! {
            <Button
                label="Actions"
                menu={view! {
                    <unstyled::MenuItem label="Move to" page=true @test_id="move">
                        <unstyled::MenuItem label="Home" @test_id="home" />
                    </unstyled::MenuItem>
                    <unstyled::MenuItem label="Copy" />
                }}
            />
        }]
    });
    let mut harness = Harness::sized(document, SCREEN);
    harness.settle();
    let at = harness.center(button);
    tap(&mut harness, at);
    harness.settle();
    let row = harness.rect(harness.find("move"));
    tap(&mut harness, row.center());
    harness.settle();
    let left = |harness: &Harness| {
        let back = harness.document().find_test_id("move.back")?;
        harness.document().node_rect(back).map(|rect| rect.left())
    };
    let rest = left(&harness).expect("the page is open");

    let back = harness.center(harness.find("move.back"));
    tap(&mut harness, back);
    let out = (0..200)
        .find_map(|_| {
            harness.frame(Vec::new());
            left(&harness).filter(|left| *left > SCREEN.x * 0.5)
        })
        .expect("the page slides out");
    // What shows of the list, beside the page.
    let row = harness.rect(harness.find("move"));
    tap(
        &mut harness,
        pos2(row.left().max(0.0) + 20.0, row.center().y),
    );
    let caught = left(&harness).expect("the page is still there");
    assert!(
        (caught - out).abs() < SCREEN.x * 0.4 && caught > rest,
        "it turns round where it is: {out} then {caught}"
    );
    harness.settle();
    assert_eq!(left(&harness), Some(rest), "and comes back in");
    let home = harness.find("home");
    assert_eq!(
        harness.document().input().focused(),
        Some(home),
        "with the keyboard on it"
    );
}
