use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::MenuItem;

fn tap(harness: &mut Harness, at: Pos2) {
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
}

/// The row's place, while the menu still shows.
fn row(harness: &Harness) -> Option<Pos2> {
    let document = harness.document();
    let row = find_text(document, document.root()?, "By name", Match::Exact)?;
    Some(document.node_rect(row)?.center())
}

#[test]
fn a_sheet_on_its_way_out_lets_a_tap_through_to_what_it_lands_on() {
    let _root = RootScope::new();
    let taps = create_signal(0);
    let (document, [menu, other]) = toolbar_of(|| {
        [
            view! {
                <MenuButton
                    label="Sort"
                    items={view! {
                        <MenuItem label="By name" />
                    }}
                />
            },
            view! {
                <Button label="Other" on_click={move || taps.update(|taps| *taps += 1)} />
            },
        ]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    let (menu, other) = (harness.center(menu), harness.center(other));

    tap(&mut harness, menu);
    harness.settle();
    let open = row(&harness).expect("a tap opens the menu");
    tap(&mut harness, other);
    harness.frame(Vec::new());
    assert_eq!(
        taps.get_untracked(),
        0,
        "a tap outside the open sheet only closes it"
    );
    let leaving = row(&harness).expect("the sheet is still on its way out");
    assert!(
        leaving.y > open.y,
        "sliding down: {leaving:?} from {open:?}"
    );

    tap(&mut harness, other);
    assert_eq!(
        taps.get_untracked(),
        1,
        "while it goes, a tap lands on what is there"
    );
    tap(&mut harness, menu);
    harness.settle();
    assert_eq!(
        row(&harness),
        Some(open),
        "and one on the menu's button opens it again"
    );
}
