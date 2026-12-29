use super::*;
use crate::reactive::*;
use crate::styled::*;

const SCREEN: Vec2 = Vec2::new(390.0, 844.0);

fn tap(harness: &mut Harness, test_id: &str) {
    let at = harness.center(harness.find(test_id));
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
}

/// The page shows from its top, and the list, once back, where it was scrolled to; so it does while
/// the page slides in and out.
#[test]
fn a_menu_scrolled_in_a_sheet_is_as_it_was_after_its_page() {
    let _root = crate::reactive::RootScope::new();
    let (document, [button]) = toolbar_of(|| {
        [view! {
            <Button
                label="Actions"
                @test_id="button"
                menu={view! {
                    <ForEach value={(0..30).collect::<Vec<usize>>()}>|item: usize|
                        <unstyled::MenuItem label={format!("Item {item}")} />
                    </ForEach>
                    <unstyled::MenuItem label="Move to" page=true @test_id="move">
                        <unstyled::MenuItem label="Home" />
                        <unstyled::MenuItem label="Work" />
                    </unstyled::MenuItem>
                }}
            />
        }]
    });
    let mut harness = Harness::sized(document, SCREEN);
    harness.settle();
    let at = harness.center(button);
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    for _ in 0..12 {
        harness.scroll(pos2(SCREEN.x / 2.0, 700.0), vec2(0.0, 200.0));
    }
    harness.settle();
    let top = |harness: &Harness, test_id: &str| {
        let node = harness.document().find_test_id(test_id)?;
        harness.document().node_rect(node).map(|rect| rect.top())
    };
    let scrolled = top(&harness, "move").expect("the list is there");
    assert!(scrolled < SCREEN.y, "it is scrolled to its end");

    tap(&mut harness, "move");
    assert_eq!(
        top(&harness, "move"),
        Some(scrolled),
        "the list stays where it was as its page comes"
    );
    harness.settle();
    let handle = harness.rect(harness.find("sheet.handle"));
    let back = harness.rect(harness.find("move.back"));
    assert!(
        back.top() >= handle.bottom() && back.bottom() <= SCREEN.y,
        "the page shows from its top: {handle:?}, {back:?}"
    );

    tap(&mut harness, "move.back");
    for frame in 0..400 {
        if let Some(row) = top(&harness, "move")
            && harness.document().find_test_id("move.back").is_none()
        {
            assert!(
                (row - scrolled).abs() < 1.0,
                "frame {frame}: the list came back at {row}, not {scrolled}"
            );
        }
        harness.frame(Vec::new());
    }
    harness.settle();
    assert_eq!(top(&harness, "move"), Some(scrolled));
}
