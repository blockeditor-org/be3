use super::*;
use crate::{DockMapping, DockSpecBar, joined_key};

const TOP: DockBarPlacement = DockBarPlacement::Over(DockEdge::Top, DockAlign::Center);

fn bar(bar: u64, owner: u64) -> DockSpecBar {
    DockSpecBar {
        bar: TabId::new(bar),
        owner: Some(TabId::new(owner)),
        placement: TOP,
        hidden: false,
        home: None,
        display: None,
    }
}

fn tabs(ids: &[u64]) -> Vec<TabId> {
    ids.iter().map(|id| TabId::new(*id)).collect()
}

#[test]
fn bars_of_one_tab_lie_in_the_order_they_were_dropped() {
    let owner = Some(TabId::new(2));
    let mut state = DockState::default();
    let declared = DockSpec {
        bars: vec![bar(20, 2), bar(21, 2), bar(22, 2)],
        ..spec(pane("main", &[1, 2]))
    };
    state.reconcile(&declared);
    assert_eq!(
        state.bars_of(owner),
        tabs(&[20, 21, 22]),
        "they start in the order they are declared"
    );
    state.place_tab_bar(TabId::new(22), TOP, 0);
    let dropped = tabs(&[22, 20, 21]);
    assert_eq!(state.bars_of(owner), dropped);
    state.reconcile(&declared);
    assert_eq!(
        state.bars_of(owner),
        dropped,
        "the code declaring its bars again keeps the order the user chose"
    );
    let restored = DockState::from_spec(&state.spec());
    assert_eq!(
        restored.bars_of(owner),
        dropped,
        "the order is saved with the layout"
    );

    // The same tab, in a dock joined in another, whose bars were declared before its layout came.
    let mut outer = DockState::default();
    outer.reconcile(&spec(pane("main", &[5])));
    let group = outer
        .host_group(
            TabId::new(5),
            &joined_key(TabId::new(5)),
            &pane("joined:5/main", &[101, 102]),
            Some(TabId::new(102)),
        )
        .expect("the hosted dock declares tabs");
    for bar in [120, 121, 122] {
        outer.add_bar(TabId::new(bar), Some(TabId::new(102)), TOP);
    }
    outer.graft(
        group,
        &restored,
        &DockMapping {
            tab: &|tab| Some(TabId::new(tab.value() + 100)),
            key: &|key| Some(format!("joined:5/{key}")),
            group: &|_| None,
        },
    );
    assert_eq!(
        outer.bars_of(Some(TabId::new(102))),
        tabs(&[122, 120, 121]),
        "and comes back where the dock is joined in another"
    );
}
