use super::*;

/// The size a docked child's hidden main view is asked at follows what its dock shows of it: a
/// phone turned on its side turns it too.
#[test]
fn a_docked_childs_main_view_has_the_size_of_the_largest_view_its_dock_shows() {
    let child = up(1, ChildMode::Live);
    let editor = EditorInstanceId(3);
    let docks = Docks::default();
    let size = || {
        let metrics = child.editor.largest_tab(&docks, editor)?;
        Some((metrics.logical.x, metrics.logical.y))
    };
    let shows = |tabs: &[(u64, (f32, f32), bool)]| {
        let asks = tabs.iter().map(|&(tab, at, stands)| TabAsk {
            editor: EditorInstanceId(1),
            view: ViewId::MAIN,
            body: ChildId(tab),
            via: vec![ChildId(1)],
            tab,
            placement: placed(rect((0.0, 0.0), at), ChildMode::Live),
            raster: 2.0,
            space: None,
            stands,
        });
        *child.editor.tab_asks.borrow_mut() = asks.collect();
    };
    assert_eq!(size(), None, "it shows nothing of it");
    shows(&[(4, (390.0, 795.0), false), (6, (100.0, 200.0), false)]);
    assert_eq!(size(), Some((390.0, 795.0)));
    shows(&[(4, (844.0, 341.0), false), (6, (900.0, 900.0), true)]);
    assert_eq!(size(), Some((844.0, 341.0)), "of those that show");
}
