use super::*;

#[test]
fn a_tab_carried_over_an_empty_pane_is_shown_in_it() {
    for hide_empty_bar in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let mut docks = docks_beside(move || {
            view! {
                <DockPane
                    id="right"
                    hide_empty_bar
                    empty={|| view! {
                        <Frame @test_id={"empty"} />
                    }}
                />
            }
        });
        let empty = docks.harness.rect(docks.harness.find("empty"));
        let opening = docks.land(empty.center());
        assert_eq!(opening.right_bottom(), empty.right_bottom());
        let landed = docks.content(2);
        assert_eq!(landed.right_bottom(), empty.right_bottom());
        assert!(opening.top() < landed.top() - 20.0, "it has a row of tabs");
    }
}
