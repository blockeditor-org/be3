use super::*;
use accesskit::{Node, NodeId, Role, Toggled, Tree, TreeId, TreeUpdate};

fn checklist_tree() -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_children(vec![NodeId(2)]);
    let mut done = Node::new(Role::CheckBox);
    done.set_label("Buy milk");
    done.set_value("x".repeat(MAX_STRING_BYTES + 1));
    done.set_toggled(Toggled::True);
    done.set_bounds(accesskit::Rect::new(8.0, 48.0, 208.0, 72.0));
    done.add_action(accesskit::Action::Click);
    done.add_action(accesskit::Action::Focus);
    done.set_author_id("checklist.done");
    TreeUpdate {
        nodes: vec![(NodeId(1), root), (NodeId(2), done)],
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(2),
    }
}

#[test]
fn frame_screens_and_reports_round_trip() {
    let mut request = view_screen(View::MAIN, 1, 2, 640, 480, 1.0);
    request.frame = Some(FrameSpec {
        chrome: FrameChrome::Drawn,
        content: Some(Rect::from_min_size(
            Pos2::new(10.0, 20.0),
            Vec2::new(300.0, 200.0),
        )),
        top_bar: TopBar::Shown,
        dialog: Some(DialogFrame {
            narrow: true,
            bottom_inset: 24.0,
            modal: false,
        }),
        anchor: Some(Rect::from_min_size(
            Pos2::new(40.0, -28.0),
            Vec2::new(120.0, 28.0),
        )),
        phone: true,
    });
    round_trips(&vec![request]);

    let frames = LayoutCommit {
        reports: vec![FrameReport {
            screen: ScreenId(1),
            content: Some(Insets {
                left: 0.0,
                top: 40.0,
                right: 0.0,
                bottom: 0.0,
            }),
            painted: vec![Rect::from_min_size(
                Pos2::new(0.0, 0.0),
                Vec2::new(640.0, 40.0),
            )],
            floating: vec![Rect::from_min_size(
                Pos2::new(8.0, 44.0),
                Vec2::new(120.0, 90.0),
            )],
            floating_painted: vec![Rect::from_min_size(
                Pos2::new(8.0, 44.0),
                Vec2::new(120.0, 90.0),
            )],
            marks: Vec::new(),
            marks_painted: Vec::new(),
            scrims: vec![Scrim {
                rect: Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(640.0, 480.0)),
                color: crate::accessibility::Color {
                    red: 0,
                    green: 0,
                    blue: 0,
                    alpha: 96,
                },
                radius: 10.0,
            }],
            drawing: vec![Rect::from_min_size(
                Pos2::new(0.0, 0.0),
                Vec2::new(640.0, 400.0),
            )],
            claims: vec![PressClaim {
                modifiers: Modifiers {
                    logo: true,
                    ..Modifiers::default()
                },
                rect: Rect::from_min_size(Pos2::new(0.0, 40.0), Vec2::new(320.0, 440.0)),
            }],
            description: Some(crate::accessibility::Description {
                kept: Vec::new(),
                tree: Some((&checklist_tree()).into()),
            }),
            actions: Some(vec![
                DescribedAction {
                    id: "checklist.clear".to_owned(),
                    label: "Clear completed".to_owned(),
                    glyph: Some("trash-2".to_owned()),
                    shortcut: Some(KeyChord::new(
                        Key::K,
                        Modifiers {
                            ctrl: true,
                            shift: true,
                            ..Modifiers::default()
                        },
                    )),
                    enabled: false,
                    checked: None,
                    live: true,
                },
                DescribedAction {
                    id: "checklist.hide-done".to_owned(),
                    label: "Hide completed".to_owned(),
                    glyph: None,
                    shortcut: None,
                    enabled: true,
                    checked: Some(true),
                    live: false,
                },
            ]),
            anchored: None,
            work_area: None,
            laid_view: Some(crate::ViewFrame {
                view: Rect::from_min_size(Pos2::new(-40.0, 12.0), Vec2::new(800.0, 600.0)),
                scale: 0.5,
            }),
            backdrop: Some(crate::accessibility::Color {
                red: 16,
                green: 18,
                blue: 24,
                alpha: 255,
            }),
        }],
        ..frame(1)
    };
    let encoded = be_wasm_schema::encode(&frames).unwrap();
    assert_eq!(
        be_wasm_schema::encode(&be_wasm_schema::decode::<LayoutCommit>(&encoded).unwrap()).unwrap(),
        encoded,
        "AccessKit compares nodes by the order their properties were set in, so compare encodings"
    );
}
