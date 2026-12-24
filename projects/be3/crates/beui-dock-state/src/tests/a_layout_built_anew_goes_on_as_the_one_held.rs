use super::*;

/// A layout crosses to another app and back as a spec, which says neither which window is which nor
/// what is hidden.
#[test]
fn a_layout_built_anew_goes_on_as_the_one_held() {
    let tab = TabId::new;
    let mut held = DockState::new([tab(1), tab(2)]);
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 100.0));
    let front = held.open_window(rect, vec![tab(3), tab(4)]);
    let hidden = held.open_window(rect, vec![tab(5)]);
    held.hide_window(hidden);
    held.show(tab(2));
    held.show(tab(4));

    let anew = DockState::from_spec(&held.spec()).following(&held);
    assert_eq!(anew.windows(), held.windows());
    assert_eq!(anew.leaves(front), held.leaves(front));
    assert!(anew.is_hidden(hidden));
    assert_eq!(anew.focused_tab(), Some(tab(4)));
    assert_eq!(anew.recent_tabs(), held.recent_tabs());
    assert_eq!(anew.shows(), held.shows());

    let mut spec = held.spec();
    spec.windows.remove(0);
    let mut without = DockState::from_spec(&spec).following(&held);
    assert_eq!(without.windows(), [front], "the one left is the same");
    let opened = without.open_window(rect, vec![tab(6)]);
    assert!(
        !held.surfaces().contains(&opened),
        "a new one takes no id that was held"
    );
}
