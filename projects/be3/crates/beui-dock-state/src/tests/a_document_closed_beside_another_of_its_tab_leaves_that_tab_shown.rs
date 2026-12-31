use super::*;

/// As a document's history does, which a restart does not show again: of what was shown before,
/// only the last is known then.
#[test]
fn a_document_closed_beside_another_of_its_tab_leaves_that_tab_shown() {
    let [files, document, history] = [1, 2, 3].map(TabId::new);
    let laid_out = DockSpecNode::Pane(DockSpecPane {
        entries: vec![
            DockSpecEntry::Tab(files),
            DockSpecEntry::Group {
                key: "document".to_owned(),
                kind: DockGroupKind::Documents,
                root: Box::new(split(
                    "beside",
                    Direction::Horizontal,
                    0.5,
                    pane("left", &[2]),
                    pane("right", &[3]),
                )),
            },
        ],
        active: 1,
        ..pane_spec("editors")
    });
    let mut state = DockState::from_spec(&DockSpec {
        focus: Some(history),
        ..spec(laid_out)
    });
    assert_eq!(state.focused_tab(), Some(history));
    assert!(state.close(history));
    assert_eq!(state.focused_tab(), Some(document));
}
