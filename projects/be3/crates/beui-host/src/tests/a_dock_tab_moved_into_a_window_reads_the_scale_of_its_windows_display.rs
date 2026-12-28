use super::*;
use crate::reactive::*;
use crate::{WindowId, WindowReport};

/// Keeps every scale its window is laid out at.
#[component]
fn ScaleLog(scales: Signal<Vec<f32>>) -> NodeId {
    let scale = pixels_per_point();
    create_effect(move || {
        let scale = scale.get();
        // Hidden for a moment as it is moved, it may hear the scale it has again.
        if scales.with_untracked(|scales| scales.last() != Some(&scale)) {
            scales.update(|scales| scales.push(scale));
        }
    });
    view! {
        <Frame @test_id="program" />
    }
}

#[test]
fn a_dock_tab_moved_into_a_window_reads_the_scale_of_its_windows_display() {
    let _root = crate::reactive::RootScope::new();
    let layout = dock::DockingLayout::<u64>::new();
    let scales = create_signal(Vec::<f32>::new());
    let dock = NodeRef::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="desktop">
                        <dock::DockTab id={1u64} title="Program">
                            <ScaleLog scales />
                        </dock::DockTab>
                        <dock::DockTab id={2u64} title="Other">
                            <Frame />
                        </dock::DockTab>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let docked = layout.snapshot();

    let dock = dock.get();
    let tab = harness.center(dock_tab(harness.document(), dock, "Program"));
    let nowhere = pos2(-60.0, -40.0);
    press_in(&mut harness, WindowId::MAIN, tab, true);
    harness.frame(vec![Input::PointerMoved(tab + vec2(30.0, 30.0))]);
    harness.frame(vec![Input::PointerLeft]);
    harness.frame(vec![Input::PointerMoved(nowhere)]);
    press_in(&mut harness, WindowId::MAIN, nowhere, false);
    harness.frame(Vec::new());
    let window = window_showing(&harness, dock, "Program");
    assert_ne!(window, WindowId::MAIN);
    harness.report_window(WindowReport::Scaled {
        window,
        pixels_per_point: 2.5,
    });
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        scales.get_untracked(),
        [1.0, 2.5],
        "its panel, built in the main window, is in this one now"
    );

    layout.restore(docked);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(scales.get_untracked(), [1.0, 2.5, 1.0], "and back");
}
