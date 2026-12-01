use super::*;
use crate::native::with_reactive_scope;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled;
use crate::unstyled::{
    CompositeItem, CompositeItemHandle, Navigation, Roving, RovingLayout, RovingOptions,
};
use accesskit::Role;

const ROW: f32 = 20.0;
const SHOWN: f32 = 100.0;

#[derive(Clone, Copy)]
struct Held {
    column: Roving<usize>,
    grid: Roving<usize>,
    line: Roving<usize>,
}

/// PageDown moves a column by as many items as the nearest vertical scroll around it shows,
/// past a horizontal scroll nearer it; in a grid the arrows, Home and End skip disabled cells;
/// and a wrapping line wraps past a disabled item.
#[test]
fn a_composite_pages_by_its_scroll_and_its_arrows_skip_disabled_items() {
    let _root = crate::reactive::RootScope::new();
    let held = StoredCell::new(None::<Held>);
    let document = build_node(move || {
        let roving = |count: usize, disabled: &'static [usize]| {
            Roving::new(
                create_memo(move || (0..count).collect()),
                create_memo(|| None),
                RovingOptions {
                    disabled: Some(Func::new(move |key: usize| disabled.contains(&key))),
                    ..RovingOptions::default()
                },
            )
        };
        let column = roving(20, &[]);
        held.set(Some(Held {
            column,
            grid: roving(9, &[0, 4, 8]),
            line: roving(5, &[4]),
        }));
        let items = create_memo(|| (0..20usize).collect::<Vec<_>>());
        view! {
            <Frame width=200.0 height=SHOWN>
                <styled::Scroll>
                    <styled::Scroll direction=Direction::Horizontal>
                        <List spacing=0.0>
                            <ForEach value={items}>|key: usize| {
                                view! {
                                    <CompositeItem
                                        roving={column}
                                        item_key=key
                                        role=Role::ListBoxOption
                                        label={format!("Item {key}")}
                                        on_key={move |press: KeyPress| {
                                            column.navigate(
                                                &key,
                                                &press,
                                                Navigation::new(RovingLayout::Column),
                                            )
                                        }}
                                    >|_: CompositeItemHandle| {
                                        view! {
                                            <Frame width=400.0 height=ROW />
                                        }
                                    }</CompositeItem>
                                }
                            }</ForEach>
                        </List>
                    </styled::Scroll>
                </styled::Scroll>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let Held { column, grid, line } = held.get().expect("the composites");

    harness.key(Key::Tab, Modifiers::NONE);
    assert_eq!(untrack(|| column.focused()), Some(0));
    harness.key(Key::PageDown, Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        untrack(|| column.focused()),
        Some((SHOWN / ROW) as usize),
        "a page is as many rows as the vertical scroll shows, not the horizontal one's width or the window"
    );

    let mut at = |roving: Roving<usize>, from: usize, key: Key, navigation: Navigation| {
        with_reactive_scope(harness.document_mut(), || roving.target(&from, key, navigation))
    };
    let columns = Navigation::new(RovingLayout::Columns(3));
    assert_eq!(at(grid, 1, Key::ArrowDown, columns), Some(7), "Down skips a disabled cell");
    assert_eq!(at(grid, 7, Key::ArrowUp, columns), Some(1), "and so does Up");
    assert_eq!(at(grid, 5, Key::Home, columns), Some(1), "Home reaches the first enabled cell");
    assert_eq!(at(grid, 3, Key::End, columns), Some(7), "End the last enabled one");

    let wrapping = Navigation::wrapping(RovingLayout::Line);
    assert_eq!(
        at(line, 3, Key::ArrowRight, wrapping),
        Some(0),
        "a wrapping line wraps past a disabled last item"
    );
    assert_eq!(at(line, 0, Key::ArrowUp, wrapping), Some(3), "and back to the last enabled one");
}
