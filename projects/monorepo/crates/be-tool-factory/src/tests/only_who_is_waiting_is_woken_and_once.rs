use super::*;

#[test]
fn only_who_is_waiting_is_woken_and_once() {
    let world = World::new();
    world.ok("ada", &["next"]);
    assert_eq!(woken(&world, "session_a"), 0);
    world.add("=== a: One\n\n=== b: Two\n");
    assert_eq!(woken(&world, "session_a"), 1);
    world.add("=== c: Three\n");
    assert_eq!(woken(&world, "session_a"), 1);
}
