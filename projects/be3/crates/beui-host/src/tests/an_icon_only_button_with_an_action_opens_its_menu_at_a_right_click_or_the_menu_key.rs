use super::*;
use crate::icons::ICON_X;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn an_icon_only_button_with_an_action_opens_its_menu_at_a_right_click_or_the_menu_key() {
    let _root = crate::reactive::RootScope::new();
    let clicks = create_signal(0);
    let open = create_signal(false);
    let (document, [button]) = toolbar_of(|| {
        [view! {
            <Button
                label="Chat"
                glyph=ICON_X
                icon_only=true
                open
                menu={view! {
                    <MenuItem label="Quit" />
                }}
                on_click={move || clicks.update(|clicks| *clicks += 1)}
            />
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.frame(Vec::new());
    let pos = harness.center(button);
    harness.click(pos);
    assert_eq!((clicks.get_untracked(), open.get_untracked()), (1, false));

    harness.down(pos, PointerButton::Secondary);
    harness.up(pos, PointerButton::Secondary);
    harness.frame(Vec::new());
    assert_eq!((clicks.get_untracked(), open.get_untracked()), (1, true));

    harness.key(Key::Escape, Modifiers::NONE);
    harness.frame(Vec::new());
    for (key, held) in [
        (Key::ContextMenu, Modifiers::NONE),
        (Key::F10, Modifiers::SHIFT),
    ] {
        assert!(!open.get_untracked());
        harness.key(key, held);
        harness.frame(Vec::new());
        assert_eq!((clicks.get_untracked(), open.get_untracked()), (1, true));
        harness.key(Key::Escape, Modifiers::NONE);
        harness.frame(Vec::new());
    }
}
