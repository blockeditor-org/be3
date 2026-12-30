use super::*;

#[test]
fn child_statuses_round_trip() {
    let statuses = vec![
        ChildStatus {
            instance: EditorInstanceId(4),
            view: ViewId::MAIN,
            child: ChildId(1),
            available: true,
            state: EditorState {
                intrinsic: Some(Vec2 { x: 320.0, y: 180.0 }),
                handles_dismiss: true,
                ..EditorState::default()
            },
            card: true,
            frame: ViewState {
                actions: vec![Action {
                    id: "editor.rename".into(),
                    label: "Rename".into(),
                    glyph: "edit".into(),
                    enabled: true,
                    ..Action::default()
                }],
                menu: vec![MenuEntry::Action(MenuAction {
                    id: "editor.rename".into(),
                    ..MenuAction::default()
                })],
            },
            active: false,
            taken_back: None,
            interaction: InteractionMode::Live,
            capabilities: EditorCapabilities::default(),
            resize: ResizeMode::Both,
            error: None,
            reopens: false,
            creation: Some(CreationProgress::Uncommitted),
            preview: ChildPreview::Image(PreviewImage {
                image: 12,
                width: 320,
                height: 180,
            }),
            answer: Some(DialogAnswer::Accepted),
            picked: Some(Ok(Some(PickedBlock {
                block_id: Uuid::from_bytes([7; 16]),
                block_type: Uuid::from_bytes([8; 16]),
                linked: true,
                name: Some("Notes".to_owned()),
                placed: None,
                at: None,
            }))),
            title: None,
            icon: None,
            group: None,
            raised: 0,
            rung: 0,
            unresponsive: false,
            notice: None,
        },
        ChildStatus {
            instance: EditorInstanceId(4),
            view: ViewId::MAIN,
            child: ChildId(2),
            available: false,
            state: EditorState {
                presents: true,
                ..EditorState::default()
            },
            card: false,
            frame: ViewState::default(),
            active: false,
            taken_back: None,
            interaction: InteractionMode::Live,
            capabilities: EditorCapabilities::default(),
            resize: ResizeMode::Both,
            error: Some("Canvas stopped 3 times showing this".into()),
            reopens: true,
            creation: None,
            preview: Default::default(),
            answer: None,
            picked: None,
            title: Some("Terminal — ~/be3".into()),
            icon: Some(Picture {
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 4],
            }),
            group: Some("org.example.Terminal".into()),
            raised: 3,
            rung: 1,
            unresponsive: true,
            notice: Some("Click to use this window".into()),
        },
    ];
    assert_eq!(
        be_wasm_schema::decode::<Vec<ChildStatus>>(&be_wasm_schema::encode(&statuses).unwrap()),
        Ok(statuses),
        "statuses keep their menus, flattened, what a picker answered and what a window says"
    );
}
