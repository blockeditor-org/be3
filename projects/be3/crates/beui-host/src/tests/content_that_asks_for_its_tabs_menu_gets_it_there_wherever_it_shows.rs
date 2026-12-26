use accesskit::Role;

use super::*;
use crate::dock::{DockTabControl, DockingLayout, use_dock_tab};
use crate::reactive::*;
use be_lib_stable_hash::HashMap;

type Controls = Stored<RefCell<HashMap<u64, DockTabControl>>>;

#[component]
fn Program(id: u64, controls: Controls) -> NodeId {
    let control = use_dock_tab().expect("it is in a tab");
    controls.value().borrow_mut().insert(id, control);
    view! {
        <Frame width=200.0 height=120.0>
            <unstyled::Button
                @test_id={format!("program.{id}")}
                label="Program"
            >|_: unstyled::ButtonHandle|
                <Frame width=100.0 height=60.0 />
            </unstyled::Button>
        </Frame>
    }
}

/// What an open menu offers, by name.
fn items(harness: &Harness) -> Vec<String> {
    let nodes = harness.accessible();
    let items = nodes.iter().filter(|node| node.role() == Role::MenuItem);
    let mut items: Vec<String> = items
        .filter_map(|node| node.label().map(str::to_owned))
        .collect();
    items.sort();
    items
}

/// A program's window has its tab's menu whatever shows it: a floating window, one full screen, a
/// dialog, or a phone's stacked dock, where no tab has a view to open one over.
#[test]
fn content_that_asks_for_its_tabs_menu_gets_it_there_wherever_it_shows() {
    let _root = crate::reactive::RootScope::new();
    for viewport in [WIDE_VIEWPORT, PHONE_VIEWPORT] {
        let controls: Controls = store(RefCell::new(HashMap::default()));
        let layout = DockingLayout::<u64>::new();
        let dialog = create_signal(false);
        let document = build_node(move || {
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout>
                        <dock::DockPane id="desktop">
                            <dock::DockTab id=1u64 title="Docked">
                                <Frame />
                            </dock::DockTab>
                        </dock::DockPane>
                        <dock::DockWindow
                            id="window"
                            opens={dock::DockWindowOpening::Sized(vec2(360.0, 240.0))}
                        >
                            <dock::DockPane id="program">
                                <dock::DockTab
                                    id=2u64
                                    title="Floating"
                                    may_fullscreen=true
                                    may_hide=true
                                    on_close={|| {}}
                                >
                                    <Program id=2u64 controls />
                                </dock::DockTab>
                            </dock::DockPane>
                        </dock::DockWindow>
                        <Show value={dialog}>
                            <dock::DockDialog
                                id=3u64
                                parent=2u64
                                title="Dialog"
                                size={vec2(200.0, 120.0)}
                                on_close={|| {}}
                            >
                                <Program id=3u64 controls />
                            </dock::DockDialog>
                        </Show>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, viewport);
        layout.show(&2);
        harness.settle();
        let ask = |harness: &mut Harness, id: u64| {
            let program = format!("program.{id}");
            harness.click(harness.center(harness.find(&program)));
            harness.settle();
            let before = harness.document().focus_ancestry();
            assert_eq!(before.first(), Some(&harness.find(&program)));
            let at = harness.rect(harness.find(&program)).min + vec2(20.0, 8.0);
            controls.value().borrow()[&id].open_menu(at);
            harness.settle();
            let offered = items(harness);
            harness.key(Key::Escape, Modifiers::NONE);
            harness.settle();
            assert!(items(harness).is_empty(), "Escape closes it");
            let after = harness.document().focus_ancestry();
            assert_eq!(before, after, "and gives the keyboard back");
            controls.value().borrow()[&id].open_menu(at);
            harness.settle();
            assert_eq!(items(harness), offered, "it opens again");
            (at, offered)
        };
        let own = |last: &str| {
            [
                "Add next tab to this tab",
                "Close tab",
                last,
                "Hide window",
                "Split with next tab",
            ]
            .map(str::to_owned)
        };
        let (at, offered) = ask(&mut harness, 2);
        assert_eq!(offered, own("Full screen"), "at {viewport:?}");
        let hide = harness.find("dock.tab.hide");
        if viewport == WIDE_VIEWPORT {
            let menu = harness.rect(hide).min - at;
            assert!(
                menu.x.abs() < 12.0 && menu.y < 80.0,
                "where it was asked for: {menu:?}"
            );
        }
        harness.click(harness.center(harness.find("dock.tab.fullscreen")));
        harness.settle();
        assert_eq!(layout.fullscreen(), Some(2), "at {viewport:?}");
        let (_, offered) = ask(&mut harness, 2);
        let mut leave = own("Leave full screen");
        leave.sort();
        assert_eq!(offered, leave);
        harness.click(harness.center(harness.find("dock.tab.fullscreen")));
        harness.settle();
        assert_eq!(layout.fullscreen(), None, "it is over the full screen tab");

        let control = controls.value().borrow()[&2];
        control.open_menu(at);
        harness.settle();
        assert!(!items(&harness).is_empty(), "at {viewport:?}");
        control.hide_window();
        harness.settle();
        assert!(items(&harness).is_empty(), "it goes with its window");
        layout.show(&2);
        harness.settle();
        assert!(items(&harness).is_empty(), "and does not come back with it");

        dialog.set(true);
        harness.settle();
        let (_, offered) = ask(&mut harness, 3);
        assert_eq!(offered, ["Close", "Hide window"]);
    }
}
