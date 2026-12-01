use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;
use crate::unstyled::{TreeApi, TreeItem};

/// A component's api is the ref's only while the component is built: one shown again fills
/// it anew, and one gone leaves nothing, so no api whose state was disposed is handed out.
#[test]
fn a_component_ref_is_emptied_once_its_component_is_gone() {
    let _root = crate::reactive::RootScope::new();
    let api = ComponentRef::<TreeApi<usize>>::new();
    let shown = create_signal(true);
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <Show value={shown}>
                    <Tree
                        api
                        keys={vec![0usize]}
                        item={|key: usize| TreeItem { label: format!("row {key}"), depth: 0, expandable: false, expanded: false }}
                        selected=None
                    >|row: TreeRowFace<usize>|
                        <Text>{format!("row {}", row.key)}</Text>
                    </Tree>
                </Show>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    assert!(api.try_get().is_some(), "the built tree fills its ref");

    shown.set(false);
    harness.frame(Vec::new());
    assert!(api.try_get().is_none(), "a tree gone leaves its ref empty");

    shown.set(true);
    harness.frame(Vec::new());
    let filled = api
        .try_get()
        .expect("a tree built again fills its ref again");
    filled.focus(0);
    assert_eq!(filled.focused(), Some(0), "with an api whose state lives");
}
