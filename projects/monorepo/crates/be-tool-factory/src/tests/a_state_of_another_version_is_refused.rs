use super::*;

#[test]
fn a_state_of_another_version_is_refused() {
    let world = World::new();
    let git = world.git("ada");
    git.update("newer", |state| {
        state.version += 1;
        Ok(())
    })
    .unwrap();
    assert!(git.state().unwrap_err().contains("main's tip"));
}
