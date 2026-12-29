use super::*;
use crate::dock::{DockPane, DockTab, DockWindow, DockWindowOpening, DockingLayout};
use crate::dock_host::styled::use_window_chrome;
use crate::geometry::vec2;
use crate::reactive::Memo;
use crate::{MainPointer, PreferenceLayer, PreferenceSource, TextScale};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn a_window_is_larger_than_its_page_by_its_title_bar_at_any_text_size_and_pointer() {
    let _root = crate::reactive::RootScope::new();
    let size = vec2(420.0, 300.0);
    let held: Rc<Cell<Option<Memo<Vec2>>>> = Rc::default();
    let hold = held.clone();
    let document = build_node(move || {
        hold.set(Some(use_window_chrome()));
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <DockPane id="main">
                        <DockTab id=1u64 title="Tab 1">
                            <Frame @test_id="tiled" />
                        </DockTab>
                    </DockPane>
                    <DockWindow
                        id="window"
                        opens={DockWindowOpening::At(Rect::from_min_size(pos2(80.0, 60.0), size))}
                    >
                        <DockPane id="floating">
                            <DockTab id=2u64 title="Tab 2">
                                <Frame @test_id="page" />
                            </DockTab>
                        </DockPane>
                    </DockWindow>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let chrome = held.get().expect("the document was built");
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    for (pointer, scale) in [
        (MainPointer::Fine, 1.0),
        (MainPointer::Fine, 2.0),
        (MainPointer::Coarse, 1.0),
        (MainPointer::Coarse, 2.0),
    ] {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                pointer: Some(pointer),
                system_text: Some(TextScale::new(scale)),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.settle();
        let page = harness.rect(harness.find("page")).size();
        let (chrome, taken) = (chrome.get_untracked(), size - page);
        assert!(
            (chrome - taken).length() < 0.5,
            "{pointer:?} at {scale}: {chrome:?} said, {taken:?} taken"
        );
        let tiled = harness.rect(harness.find("tiled"));
        if pointer == MainPointer::Coarse {
            assert!(
                tiled.top() >= 48.0,
                "a finger has all of a tiled pane's tabs to tap: {tiled:?}"
            );
        }
    }
}
