use super::*;
use be_lib_window_system::app::SafeArea;

/// The bar lies over a page of buttons in one document: what is pressed or scrolled on it, up to its
/// ends, is not the page's, and the keyboard comes to it before the page.
#[test]
fn a_stacked_docks_bar_keeps_its_presses_and_comes_before_its_page() {
    let _root = crate::reactive::RootScope::new();
    let pressed = create_signal(0);
    let first = NodeRef::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <styled::Scroll>
                                <List spacing=0.0>
                                    <Frame @node_ref=&first>
                                        <styled::Button
                                            label="First"
                                            on_click={move || pressed.update(|pressed| *pressed += 1)}
                                        />
                                    </Frame>
                                    <ForEach value={indices(60)}>|row: usize|
                                        <styled::Button
                                            label={format!("Row {row}")}
                                            on_click={move || pressed.update(|pressed| *pressed += 1)}
                                        />
                                    </ForEach>
                                </List>
                            </styled::Scroll>
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, vec2(390.0, 600.0));
    harness.safe_area = SafeArea {
        top: 24.0,
        ..SafeArea::default()
    };
    harness.settle();
    let bar = harness.rect(harness.find("dock.stack"));
    assert!(bar.min.y > 24.0, "{bar:?} is clear of the window's own bar");
    let row = harness.rect(first.get());
    assert!(row.min.y > bar.max.y, "{row:?} starts clear of {bar:?}");
    harness.scroll_at(bar.center(), vec2(0.0, -200.0), Modifiers::NONE);
    harness.settle();
    assert_eq!(
        harness.rect(first.get()),
        row,
        "a wheel over the bar scrolls nothing"
    );
    harness.click(pos2(200.0, 400.0));
    assert_eq!(pressed.get_untracked(), 1);
    harness.scroll_at(pos2(200.0, 400.0), vec2(0.0, -200.0), Modifiers::NONE);
    harness.settle();
    assert!(harness.rect(first.get()).min.y < 0.0, "the page scrolled");
    let title = pos2(bar.min.x + 60.0, bar.center().y);
    for at in [bar.center(), title, pos2(bar.max.x - 6.0, bar.center().y)] {
        harness.click(at);
        harness.settle();
        assert_eq!(pressed.get_untracked(), 1, "a press at {at:?} is the bar's");
        // The title goes to the bar's ends, and opens the switcher.
        harness.key(Key::Escape, Modifiers::NONE);
        harness.settle();
    }
    harness.scroll_at(pos2(200.0, 400.0), vec2(0.0, 1000.0), Modifiers::NONE);
    harness.settle();
    harness.click(harness.center(first.get()));
    assert_eq!(pressed.get_untracked(), 2);
    harness.key(Key::Tab, Modifiers::SHIFT);
    let focused = harness
        .document()
        .input()
        .focused()
        .expect("something is focused");
    let at = harness.rect(focused);
    assert!(
        bar.contains_rect(at),
        "before the page comes its bar, {bar:?}, not {at:?}"
    );
}
