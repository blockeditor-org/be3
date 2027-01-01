use super::*;
use beui_core::painting::{Punches, painting};

const LONG: &str = "A title that takes all of the bar and some more than there is";

/// Pressed, the title opens the switcher, which its arrow says: behind the text, however short that
/// is, and before the bar's end where the text is cut short, also of a notice.
#[test]
fn the_title_of_a_stacked_docks_bar_has_an_arrow_whole_behind_it() {
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::EPAPER, "e_paper")] {
        let _root = crate::reactive::RootScope::new();
        let title = create_signal("Files".to_owned());
        let notice = create_signal(None::<String>);
        let document = build_node(move || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <ThemeProvider theme>
                    <dock_host::styled::DockHost>
                        <dock::Docking layout focus=FILES>
                            <DockPane id="tabs">
                                <DockTab id=FILES title notice>
                                    <Frame />
                                </DockTab>
                            </DockPane>
                        </dock::Docking>
                    </dock_host::styled::DockHost>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, VIEWPORT);
        harness.settle();
        let arrow = |harness: &Harness| {
            let arrow = harness.rect(harness.find("dock.switch.arrow"));
            let pressed = harness.rect(harness.find("dock.switch"));
            assert!(arrow.width() > 0.0 && pressed.contains_rect(arrow));
            assert!((arrow.center().y - pressed.center().y).abs() < 1.0);
            (arrow, pressed)
        };
        let (short, pressed) = arrow(&harness);
        assert!(short.right() < pressed.center().x, "it is by its text");

        title.set(LONG.to_owned());
        harness.settle();
        let output = harness.frame(Vec::new());
        let (long, _) = arrow(&harness);
        assert!(long.left() > pressed.center().x, "the text ends before it");
        let bar = painting(
            output.main(),
            VIEWPORT,
            2.0,
            Color32::from_gray(24),
            Punches::Shown,
        );
        beui_paint_snapshot::assert_painting(
            &format!("a_long_title_and_its_arrow_{name}"),
            bar.expect("the bar paints"),
        );

        notice.set(Some("Escape gives the keyboard back".to_owned()));
        harness.settle();
        arrow(&harness);
        harness.click(harness.center(harness.find("dock.switch.arrow")));
        harness.settle();
        let root = harness.document().root().expect("the document has a root");
        let switcher = find_text(
            harness.document(),
            root,
            "Nothing else is open.",
            Match::Exact,
        );
        assert!(switcher.is_some(), "the switcher opened");
    }
}
