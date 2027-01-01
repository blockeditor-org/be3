use super::*;

#[test]
fn generated_files_that_conflict_are_left_to_ci() {
    let world = World::new();
    world.hand_in("First", "Cargo.lock", "first\n");
    world.write("ada", "second", "x\n");
    world.hand_in("Second", "Cargo.lock", "second\n");
    world.hand_in("Pins", "third-party/rust/downloads.bzl", "one\n");
    world.hand_in("Pins too", "third-party/rust/downloads.bzl", "two\n");
    world.ci();
    // Only who can upload a crate can pin it.
    assert_eq!(world.state().task(4).unwrap().stage, Stage::Returned);
    assert_eq!(world.state().batch.unwrap().tasks, [1, 2, 3]);
    world.passes();
    world.ci();
    assert_eq!(world.on_main("Cargo.lock"), "first");
}
