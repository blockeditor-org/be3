use super::*;

/// The size a docked child's hidden main view is asked at follows what its dock shows of it: a
/// phone turned on its side turns it too, and a panel beside the document is no less room.
#[test]
fn a_docked_childs_main_view_has_the_size_of_what_its_dock_shows_of_it() {
    let child = up(1, ChildMode::Live);
    let editor = EditorInstanceId(3);
    let docks = Docks::default();
    let size = || {
        let metrics = child.editor.docked_size(&docks, editor)?;
        Some((metrics.logical.x, metrics.logical.y))
    };
    // Each view is laid out from its own corner, and stands at `at` within `bounds`.
    let shows = |tabs: &[(u64, Rect, Rect, bool)]| {
        let asks = tabs.iter().map(|&(tab, at, bounds, stands)| TabAsk {
            editor: EditorInstanceId(1),
            view: ViewId(tab),
            body: ChildId(tab),
            via: vec![ChildId(1)],
            tab,
            placement: placed(at.translate(-at.min.to_vec2()), ChildMode::Live),
            raster: 2.0,
            space: Some(AnchorSpace {
                to_host: HostTransform {
                    origin: at.min,
                    ..HostTransform::IDENTITY
                },
                bounds,
                insets: Default::default(),
            }),
            stands,
        });
        *child.editor.tab_asks.borrow_mut() = asks.collect();
    };
    assert_eq!(size(), None, "it shows nothing of it");

    let phone = rect((0.0, 0.0), (390.0, 844.0));
    let page = rect((0.0, 49.0), (390.0, 844.0));
    shows(&[(4, page, phone, false)]);
    assert_eq!(size(), Some((390.0, 795.0)));
    let turned = rect((0.0, 0.0), (844.0, 390.0));
    let page = rect((0.0, 49.0), (844.0, 390.0));
    shows(&[(4, page, turned, false), (6, turned, turned, true)]);
    assert_eq!(size(), Some((844.0, 341.0)), "of those that show");

    let desk = rect((0.0, 0.0), (1100.0, 720.0));
    let canvas = rect((260.0, 40.0), (820.0, 720.0));
    let panel = rect((820.0, 80.0), (1100.0, 480.0));
    let display = rect((0.0, 0.0), (1920.0, 1080.0));
    let away = rect((1500.0, 0.0), (1800.0, 1000.0));
    shows(&[
        (4, canvas, desk, false),
        (6, panel, desk, false),
        (8, away, display, false),
    ]);
    let beside = "with the panel beside it, and not the one on another display";
    assert_eq!(size(), Some((840.0, 680.0)), "{beside}");
}
