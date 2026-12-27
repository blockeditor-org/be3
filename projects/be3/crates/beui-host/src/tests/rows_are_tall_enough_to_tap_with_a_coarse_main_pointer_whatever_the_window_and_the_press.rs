use super::*;
use crate::MainPointer;
use crate::NodeId;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::CollectionItem;

/// A row that acts, one with a control beside it and one of a list measure the same: 52 points with
/// a coarse main pointer and less with a fine one, in a wide dialog and a narrow one, opened by a
/// press of either. The control and a search's row grow with them.
#[test]
fn rows_are_tall_enough_to_tap_with_a_coarse_main_pointer_whatever_the_window_and_the_press() {
    const TOUCH_ROW: f32 = 52.0;
    let _root = crate::reactive::RootScope::new();
    let opener = NodeRef::new();
    let open = create_signal(false);
    let document = build_node(move || {
        view! {
            <List spacing=8.0>
                <Button @node_ref=&opener label="Open" on_click={move || open.set(true)} />
                <Dialog open={open} title="Rows" on_dismiss={move || open.set(false)}>
                    <Rows />
                </Dialog>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(1200.0, 800.0));
    harness.frame(Vec::new());
    let at = harness.center(opener.get());
    let heights = |harness: &mut Harness| {
        harness.settle();
        ["acts", "controlled", "listed.0"].map(|row| harness.rect(harness.find(row)).height())
    };

    harness.click(at);
    let grows = |harness: &Harness| {
        ["control", "search.item.found"].map(|part| harness.rect(harness.find(part)).height())
    };
    let [compact, controlled, listed] = heights(&mut harness);
    assert!(compact < TOUCH_ROW, "a mouse's row is {compact} tall");
    assert_eq!((controlled, listed), (compact, compact));

    let [control, found] = grows(&harness);
    assert!(control < 32.0 && found < TOUCH_ROW);

    let (wide, narrow) = (Vec2::new(1200.0, 800.0), Vec2::new(390.0, 800.0));
    harness.resize(narrow);
    assert_eq!(heights(&mut harness), [compact; 3], "narrowed");
    harness.main_pointer(MainPointer::Coarse);
    assert_eq!(heights(&mut harness), [TOUCH_ROW; 3], "narrow, by touch");
    harness.resize(wide);
    assert_eq!(heights(&mut harness), [TOUCH_ROW; 3], "wide, by touch");
    let [tall_control, tall_found] = grows(&harness);
    assert!(tall_control >= 32.0, "a control is {tall_control} tall");
    assert_eq!(tall_found, TOUCH_ROW);
    harness.main_pointer(MainPointer::Fine);
    assert_eq!(
        heights(&mut harness),
        [compact; 3],
        "and with a mouse again"
    );
    assert_eq!(grows(&harness), [control, found]);

    open.set(false);
    harness.settle();
    harness.tap(at);
    assert_eq!(heights(&mut harness), [compact; 3], "opened by a finger");
}

#[component]
fn Rows() -> NodeId {
    view! {
        <List spacing=0.0>
            <ActionRow @test_id="acts" label="Acts" on_click={|| {}} />
            <RowWithControls
                controls={|| view! {
                    <Button @test_id="control" label="Dismiss" on_click={|| {}} />
                }}
            >
                <ActionRow @test_id="controlled" label="Controlled" on_click={|| {}} />
            </RowWithControls>
            <Collection
                item={|_: usize| CollectionItem {
                    label: "Listed".to_owned(),
                    ..CollectionItem::default()
                }}
            >||
                <CollectionList
                    keys={vec![0usize]}
                    entry_test_id={|key: usize| format!("listed.{key}")}
                />
            </Collection>
            <SearchList
                id="search"
                items={vec![CommandPaletteItem {
                    key: "found".to_owned(),
                    title: "Found".to_owned(),
                    ..CommandPaletteItem::default()
                }]}
                on_select={|_: String| {}}
            />
        </List>
    }
}
