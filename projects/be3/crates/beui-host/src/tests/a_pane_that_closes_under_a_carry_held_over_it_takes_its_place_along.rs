use super::*;

/// Tab 2 is held still over the pane of a page that closes. It is a place no more, so tab 1 shows as it
/// did, and letting go there leaves tab 2 where it was.
#[test]
fn a_pane_that_closes_under_a_carry_held_over_it_takes_its_place_along() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let mut docks = docks_beside(move || {
        view! {
            <DockPane id="right">
                <ForEach
                    value={create_memo(move || Vec::from_iter(open.get().then_some(3u64)))}
                >|id: u64|
                    <DockTab id title={format!("Tab {id}")}>
                        <Frame @test_id={format!("content.{id}")} />
                    </DockTab>
                </ForEach>
            </DockPane>
        }
    });
    let over = docks.content(3).center();
    docks.carry();
    docks.over(over);
    docks.opening();
    open.set(false);
    docks.harness.frames_to_settle();
    let opening = docks.harness.document().find_test_id("dock.drop");
    assert!(opening.is_none(), "the place went with the pane");
    docks.content(1);
    docks.harness.up(over, PointerButton::Primary);
    docks.harness.frames_to_settle();
    docks.content(1);
    let titles = docks.titles();
    assert!(
        titles.iter().any(|(title, _)| title == "Tab 2"),
        "{titles:?}"
    );
}
