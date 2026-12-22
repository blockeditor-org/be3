use super::*;
use crate::primitives::{Frame, List};
use crate::unstyled::{ContextMenu, ContextMenuApi, MenuPopup, MenuToolbar, PopupHandle};

#[test]
fn removing_a_menus_toolbar_while_it_shows_closes_it_and_opens_no_menu() {
    let _root = crate::reactive::RootScope::new();
    let placed = create_signal(true);
    let selected = create_signal(None::<Rect>);
    let menu = ComponentRef::<ContextMenuApi>::new();
    let document = build_node(move || {
        view! {
            <ContextMenu
                api=menu
                toolbar_at={selected}
                on_toolbar_close={move || selected.set(None)}
                items={view! {
                    <MenuItem label="Copy" />
                }}
            >||
                <List spacing=0.0>
                    <Frame width=100.0 height=40.0 />
                    <MenuPopup>|_: PopupHandle|
                        <Frame width=80.0 height=60.0 />
                    </MenuPopup>
                    <Show value={placed}>
                        <MenuToolbar>||
                            <Frame width=60.0 height=20.0 />
                        </MenuToolbar>
                    </Show>
                </List>
            </ContextMenu>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    selected.set(Some(Rect::from_min_size(
        pos2(20.0, 20.0),
        vec2(40.0, 10.0),
    )));
    harness.settle();
    assert!(
        menu.get().toolbar(harness.document()).is_some(),
        "the toolbar shows over the selection"
    );

    placed.set(false);
    harness.settle();
    assert_eq!(
        selected.get_untracked(),
        None,
        "without its toolbar, the selection asks for none"
    );
    assert!(!menu.get().built(), "and no menu opens in its place");
}
