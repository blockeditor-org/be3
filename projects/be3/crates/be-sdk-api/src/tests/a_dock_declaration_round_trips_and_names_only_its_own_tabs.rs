use super::*;

#[test]
fn a_dock_declaration_round_trips_and_names_only_its_own_tabs() {
    let commit = |declaration| LayoutCommit {
        docks: vec![DockMessage::Declare(DockDeclare {
            instance: EditorInstanceId(1),
            declaration: Some(declaration),
        })],
        ..frame(1)
    };
    let message = commit(declaration());
    round_trips(&message);
    assert_eq!(message.validate(), Ok(()));
    let own = DockTabPath::own(4);
    let through = own.clone().through(ChildId(9));
    assert_eq!(through.within(ChildId(9)), Some(own));

    let mut spliced = declaration();
    assert!(spliced.splice(3, ChildId(9), "nested/09", &child_declaration(), None));
    assert_eq!(spliced.validate(), Ok(()));
    assert_eq!(
        commit(spliced).validate(),
        Err(DecodeError::MalformedPayload)
    );

    let mut deep = declaration();
    deep.tabs[2].tab.via = vec![ChildId(1); MAX_DOCK_NESTING + 1];
    assert_eq!(
        deep.validate(),
        Err(DecodeError::LimitExceeded("dock nesting"))
    );
}
