use super::*;

/// The files' field, focused as the switcher opens, is given the focus back as it closes: that takes
/// nothing from the page picked, which has yet to show.
#[test]
fn a_tab_picked_from_the_switcher_takes_the_keyboard_once_it_shows() {
    let tiled = vec2(1200.0, 600.0);
    for (size, beside) in [(VIEWPORT, false), (tiled, false), (tiled, true)] {
        let mut pages = pages(size);
        pages.open(2, false);
        if beside {
            // The files stay in sight, and page 2 is behind another.
            pages.open(3, true);
            pages.change(|pages| {
                let mut state = pages.host.state().get_untracked();
                let leaf = state.find(TabId::new(FILES)).expect("they are open").leaf;
                let side = dock::Side::Left;
                state.drop_tab(TabId::new(FILES), dock::DockDrop::Split { leaf, side });
                pages.host.restore(state);
            });
            pages.change(|pages| pages.layout.show(&3));
        }
        pages.change(|pages| pages.layout.show(&FILES));
        pages.harness.settle();
        let field = pages.harness.center(pages.harness.find("field.1"));
        pages.harness.click(field);
        pages.harness.type_text("a");
        let stacked = pages.harness.document().find_test_id("dock.switch");
        match stacked {
            Some(switch) => {
                let at = pages.harness.center(switch);
                pages.harness.click(at);
                pages.harness.settle();
                let tab = pages.harness.find("dock.switcher.tab.2");
                let at = pages.harness.center(tab);
                pages.harness.click(at);
            }
            None => {
                pages.change(|pages| pages.host.begin_switch(false));
                let row = pages.harness.find("dock.switch.2");
                let at = pages.harness.center(row);
                pages.harness.click(at);
            }
        }
        pages.harness.settle();
        pages.change(|pages| pages.whole.update(|whole| whole.push(2)));
        pages.harness.settle();
        pages.harness.type_text("b");
        assert_eq!(
            [1, 2].map(|id| holds(&pages, id)),
            ["a", "b"],
            "{size:?} {beside}"
        );
    }
}
