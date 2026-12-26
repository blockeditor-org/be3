use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROWS: usize = 300;
const ROW_HEIGHT: f32 = 30.0;

/// A scroll takes the focus itself, so its keys scroll it: its rows are within the focused node
/// and are culled all the same.
#[test]
fn a_scroll_that_holds_the_focus_lays_out_only_the_rows_near_the_view() {
    let _root = crate::reactive::RootScope::new();
    let rows: Vec<NodeRef> = (0..ROWS).map(|_| NodeRef::new()).collect();
    let height = create_signal(ROW_HEIGHT);
    let document = build_node({
        let rows = rows.clone();
        move || {
            view! {
                <Interactive focusable=true>
                    <Offset>
                        <List spacing=0.0>
                            <ForEach value={indices(ROWS)}>|index: usize|
                                <Frame @node_ref={&rows[index]} height />
                            </ForEach>
                        </List>
                    </Offset>
                </Interactive>
            }
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    height.set(ROW_HEIGHT + 1.0);
    harness.frame(Vec::new());

    assert!(harness.document().input().focused().is_some());
    assert!(!harness.document().is_culled(rows[0].get()));
    assert!(harness.document().is_culled(rows[ROWS - 1].get()));
}
