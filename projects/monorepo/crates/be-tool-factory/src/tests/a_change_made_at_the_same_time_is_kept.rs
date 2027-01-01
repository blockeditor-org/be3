use super::*;

#[test]
fn a_change_made_at_the_same_time_is_kept() {
    let world = World::new();
    let mut first = true;
    world
        .git("ada")
        .update("one", |state| {
            if std::mem::take(&mut first) {
                world.add("=== a: Meanwhile\n");
            }
            state.next_batch += 1;
            Ok(())
        })
        .unwrap();
    let state = world.state();
    assert_eq!((state.next_batch, state.tasks.len()), (2, 1));
}
