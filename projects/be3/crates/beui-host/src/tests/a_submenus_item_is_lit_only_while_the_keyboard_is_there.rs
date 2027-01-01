use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_submenus_item_is_lit_only_while_the_keyboard_is_there() {
    let _root = crate::reactive::RootScope::new();
    let (document, [button]) = toolbar_of(|| {
        [view! {
            <Button
                label="Edit"
                menu={view! {
                    <MenuItem label="Rename" />
                    <MenuItem label="Share">
                        <MenuItem label="Email" />
                        <MenuItem label="Link" />
                    </MenuItem>
                }}
            />
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    harness.click(harness.center(button));
    harness.settle();
    let at = |harness: &Harness, label: &str| {
        let root = harness.document().root().expect("the document has a root");
        let found = find_text(harness.document(), root, label, Match::Exact);
        harness.center(found.unwrap_or_else(|| panic!("{label} is shown")))
    };
    let share = at(&harness, "Share");
    harness.frame(vec![Input::PointerMoved(share)]);
    harness.pause(unstyled::SUBMENU_DELAY * 2);
    harness.settle();
    let link = at(&harness, "Link");
    harness.frame(vec![Input::PointerMoved(link)]);
    harness.settle();
    let mut lit = highlights(&mut harness);
    lit.sort_by(f32::total_cmp);
    assert_eq!(lit.len(), 2, "the item and the row its submenu is of");

    harness.frame(vec![Input::PointerMoved(share)]);
    harness.settle();
    let [row] = highlights(&mut harness)[..] else {
        panic!("only the row the pointer is back on is lit");
    };
    assert!((row - share.y).abs() < 4.0);

    let link = link + Vec2::new(1.0, 0.0);
    harness.frame(vec![Input::PointerMoved(link)]);
    harness.settle();
    assert!(highlights(&mut harness).contains(&lit[1]), "and back");
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.settle();
    let up = highlights(&mut harness);
    assert!(
        up.len() < 3 && !up.contains(&lit[1]),
        "the keys go on from there"
    );
}
