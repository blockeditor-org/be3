use super::*;
use crate::dock::{DockTabControl, DockWindowPlace, DockingLayout, use_dock_tab};
use crate::reactive::*;

#[test]
fn content_that_hides_its_window_hides_the_one_its_dialog_is_over() {
    let _root = crate::reactive::RootScope::new();
    let control = create_signal(None::<DockTabControl>);
    let layout = DockingLayout::<u64>::new();
    let at = Rect::from_min_size(pos2(100.0, 80.0), vec2(360.0, 240.0));
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <dock::DockWindow id="window" opens={dock::DockWindowOpening::At(at)}>
                        <dock::DockPane id="program">
                            <dock::DockTab id=1u64 title="Program" may_hide=true>
                                <Frame />
                            </dock::DockTab>
                        </dock::DockPane>
                    </dock::DockWindow>
                    <dock::DockDialog
                        id=2u64
                        parent=1u64
                        title="Dialog"
                        size={vec2(200.0, 120.0)}
                        content={move || {
                            let tab = use_dock_tab();
                            control.update(|control| *control = tab);
                            view! {
                                <Frame @test_id="dialog" />
                            }
                        }}
                    />
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let hidden = || layout.window_place(&1) == Some(DockWindowPlace::Hidden);
    assert!(!hidden());
    let control = control.get_untracked().expect("the dialog is built");
    control.hide_window();
    harness.settle();
    assert!(hidden(), "a dialog hides with what it is over");
    layout.show(&1);
    harness.settle();
    assert!(!hidden(), "and shows with it again");
}
