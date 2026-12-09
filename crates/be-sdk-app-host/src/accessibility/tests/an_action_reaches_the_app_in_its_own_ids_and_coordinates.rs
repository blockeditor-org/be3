use be_sdk_api::accesskit::{Point, TextPosition, TextSelection};

use super::*;

#[test]
fn an_action_reaches_the_app_in_its_own_ids_and_coordinates() {
    let mut graft = Graft::new(7);
    graft
        .update(
            update(
                vec![
                    (100, parent(Role::Window, &[101, 102])),
                    (101, labelled(Role::TextInput, "Note")),
                    (102, labelled(Role::ScrollView, "List")),
                ],
                Some(100),
                101,
            ),
            &[],
        )
        .expect("the update is a tree");
    let grafted = graft.grafted(
        Placing {
            title: Some("Text"),
            area: Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 100.0)),
            transform: Affine::translate((100.0, 50.0)) * Affine::scale(2.0),
        },
        true,
        true,
    );
    let (note, _) = sent(&grafted, "Note").unwrap();
    let (list, _) = sent(&grafted, "List").unwrap();
    let request = |target, data| ActionRequest {
        action: Action::SetTextSelection,
        target_tree: TreeId::ROOT,
        target_node: target,
        data: Some(data),
    };

    let at = |node, character_index| TextPosition {
        node,
        character_index,
    };
    let selects = graft
        .app_request(request(
            note,
            ActionData::SetTextSelection(TextSelection {
                anchor: at(note, 1),
                focus: at(note, 3),
            }),
        ))
        .expect("the node is the graft's");
    assert_eq!(selects.target_node, NodeId(101));
    assert_eq!(
        selects.data,
        Some(ActionData::SetTextSelection(TextSelection {
            anchor: at(NodeId(101), 1),
            focus: at(NodeId(101), 3),
        })),
        "a selection's ends are named in the app's ids"
    );

    let scrolls = graft
        .app_request(request(
            list,
            ActionData::ScrollToPoint(Point::new(140.0, 90.0)),
        ))
        .unwrap();
    assert_eq!(
        scrolls.data,
        Some(ActionData::ScrollToPoint(Point::new(20.0, 20.0))),
        "a point to scroll to is where the app's tree has it, at the screen's origin and zoom"
    );

    let offset = graft
        .app_request(request(
            list,
            ActionData::SetScrollOffset(Point::new(0.0, 30.0)),
        ))
        .unwrap();
    assert_eq!(
        offset.data,
        Some(ActionData::SetScrollOffset(Point::new(0.0, 30.0))),
        "a scroll offset is in the target's own coordinates, which grafting leaves alone"
    );

    assert!(
        graft
            .app_request(request(
                note,
                ActionData::SetTextSelection(TextSelection {
                    anchor: at(note, 0),
                    focus: at(NodeId(101), 0),
                }),
            ))
            .is_none(),
        "a selection that ends on a node not the graft's is not the app's"
    );
}
