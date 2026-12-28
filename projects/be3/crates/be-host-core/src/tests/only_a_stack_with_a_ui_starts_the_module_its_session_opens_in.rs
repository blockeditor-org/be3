use super::*;

/// A run for a push, say, may open no session, and would have a module loaded for nothing.
#[test]
fn only_a_stack_with_a_ui_starts_the_module_its_session_opens_in() {
    let dir = std::env::temp_dir().join(format!("be-host-core-opens-in-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("the directory is made");
    for (background, opens_in) in [(false, Some(be_block_content::VIEW_TYPE)), (true, None)] {
        let store = AccountStore::open(dir.join("accounts.sqlite3")).expect("the accounts open");
        let mut state = StackState::open(store, background).expect("the stack's state opens");
        state.identity = Some([1; 32]);
        state.organization = Some(Organization {
            id: Uuid::new_v4(),
            name: "Looms".to_owned(),
            kind: be_block_protocol::OrganizationKind::Company,
            role: OrganizationRole::Member,
            escrows: Vec::new(),
        });
        let config = state.stack_config(dir.clone()).expect("a stack can run");
        assert_eq!(config.opens_in, opens_in);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
