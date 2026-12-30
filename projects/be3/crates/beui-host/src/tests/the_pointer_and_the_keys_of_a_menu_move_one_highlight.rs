use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn the_pointer_and_the_keys_of_a_menu_move_one_highlight() {
    let _root = crate::reactive::RootScope::new();
    let region = NodeRef::new();
    let (document, [menu]) = toolbar_of(move || {
        let items = view! {
            <unstyled::MenuItem label="Copy" />
            <unstyled::MenuItem label="Paste" />
            <unstyled::MenuItem label="Move to">
                <unstyled::MenuItem label="Archive" />
                <unstyled::MenuItem label="Trash" />
            </unstyled::MenuItem>
        };
        [view! {
            <ContextMenu items>
                <MenuRegion @node_ref=&region />
            </ContextMenu>
        }]
    });
    let region = region.get();
    let mut harness = Harness::new(document);
    harness.settle();
    let pos = harness.center(region);
    harness.frame(vec![Input::PointerMoved(pos)]);
    harness.frame(vec![Input::PointerButton {
        pos,
        button: PointerButton::Secondary,
        pressed: true,
    }]);
    harness.settle();
    let content = (harness.document())
        .api::<unstyled::ContextMenuApi>(menu)
        .menu();
    let rows = [0, 1, 2].map(|at| {
        let content = harness.document().api::<unstyled::MenuContentApi>(content);
        let row = content.row_button(at);
        harness.center(row)
    });
    let [copy, paste, move_to] = rows;

    harness.frame(vec![Input::PointerMoved(copy)]);
    assert_eq!(highlights(&mut harness), [copy.y]);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        highlights(&mut harness),
        [paste.y],
        "the pointer that rests lights nothing"
    );
    harness.frame(vec![Input::PointerMoved(copy + vec2(1.0, 0.0))]);
    assert_eq!(highlights(&mut harness), [copy.y], "until it moves");
    harness.frame(vec![Input::PointerMoved(pos2(
        VIEWPORT.x - 4.0,
        VIEWPORT.y - 4.0,
    ))]);
    assert_eq!(
        highlights(&mut harness),
        [copy.y],
        "and it stays as the pointer leaves"
    );

    // The row a submenu is of stays lit while the keyboard is in that.
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.settle();
    let both = highlights(&mut harness);
    assert_eq!(both.len(), 2, "one in each menu, {both:?}");
    assert!(both.contains(&move_to.y), "{both:?}");

    // While it is open beside another row the pointer's is lit at once, before it closes.
    harness.frame(vec![Input::PointerMoved(paste)]);
    let both = highlights(&mut harness);
    assert!(
        both.contains(&paste.y) && !both.contains(&move_to.y),
        "{both:?}"
    );
    harness.advance(unstyled::SUBMENU_DELAY * 2);
    harness.settle();
    assert_eq!(highlights(&mut harness), [paste.y]);
}
