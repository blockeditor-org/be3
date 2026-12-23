use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn tabs_without_room_scroll_and_keep_the_chosen_one_in_view() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal("Load");
    let document = build_node(move || {
        view! {
            <Tabs
                options={view! {
                    <unstyled::ChoiceOption value="List" label="List" />
                    <unstyled::ChoiceOption value="Load" label="Load" />
                    <unstyled::ChoiceOption value="Name" label="Name" />
                }}
                selected={chosen}
            />
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let place = |harness: &Harness, label: &str| {
        let texts = text_rects(harness);
        let found = texts.into_iter().find(|(text, _)| text == label);
        found
            .and_then(|(_, rect)| rect)
            .expect("the tab is laid out")
    };
    let room = place(&harness, "Name").max.x;
    let shows = |harness: &Harness, label: &str, width: f32| {
        let rect = place(harness, label);
        rect.min.x >= 0.0 && rect.max.x <= width
    };

    let narrow = room / 2.0;
    harness.resize(vec2(narrow, VIEWPORT.y));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(
        shows(&harness, "Load", narrow),
        "a row that lost its room scrolls to the chosen tab"
    );
    assert!(!shows(&harness, "Name", narrow), "the last tab is past it");

    chosen.set("Name");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(
        shows(&harness, "Name", narrow),
        "a tab chosen from code scrolls into view"
    );

    chosen.set("List");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(shows(&harness, "List", narrow), "and back");

    let row = place(&harness, "List").center();
    for _ in 0..8 {
        harness.scroll(row, vec2(room / 4.0, 0.0));
        harness.settle();
    }
    assert!(
        shows(&harness, "Name", narrow) && !shows(&harness, "List", narrow),
        "a person can scroll the chosen tab out of view, and it stays there"
    );
}
