use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn closing_a_panes_last_tab_keeps_its_bar_tall_and_darkens_it() {
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        let open = create_signal(true);
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <dock::DockPane
                        id="tabs"
                        empty={move || view! {
                            <Frame @test_id={"nothing_open"} />
                        }}
                    >
                        <Show value={open}>
                            <dock::DockTab id=1u64 title="Tab 1" on_close={move || open.set(false)}>
                                <Frame @test_id={"content.1"} />
                            </dock::DockTab>
                        </Show>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let tabbed = harness.frame(Vec::new());
    let top = harness.rect(harness.find("content.1")).min.y;
    let empty = WIDE_VIEWPORT.x / 2.0;
    assert!(
        widest_above(&tabbed, top, Theme::DARK.surface) > empty,
        "the rest of a bar with tabs is the surface color"
    );

    let close = harness.center(harness.find("dock.tab.1.close"));
    harness.click(close);
    harness.frame(Vec::new());
    let vacant = harness.frame(Vec::new());

    let body = harness.rect(harness.find("nothing_open"));
    assert_eq!(body.min.y, top, "the bar keeps its height with no tabs");
    assert!(
        widest_above(&vacant, top, Theme::DARK.surface) < empty
            && widest_above(&vacant, top, Theme::DARK.background) > empty,
        "the rest of a bar with no tabs is dark"
    );
    let grip = harness.rect(harness.find("dock.grip.tabs")).max.x;
    assert!(
        widest_above(&vacant, top, Theme::DARK.background) >= WIDE_VIEWPORT.x - grip - 1.0,
        "nothing but a seam lies between it and the grip"
    );
}

/// How wide the widest `fill` painted above `top` is.
fn widest_above(output: &crate::native::FrameOutput, top: f32, fill: crate::color::Color32) -> f32 {
    output
        .main()
        .shapes()
        .iter()
        .filter_map(|shape| match shape {
            crate::painter::Shape::Rect { rect, color, .. }
                if *color == fill && rect.max.y <= top =>
            {
                Some(rect.width())
            }
            _ => None,
        })
        .fold(0.0, f32::max)
}
