use super::*;

/// Each app takes a number of its own as its spawner loads it, which its texture generations
/// are above (`App::epoch`): an app started again, on the same host or another, never shows a
/// generation the one before showed, though each app numbers its own textures from one.
#[test]
fn each_app_numbers_its_generations_apart() {
    let host = host();
    let source = guest("");
    let first = host.load_bytes(source.as_bytes()).unwrap();
    let second = host.clone().load_bytes(source.as_bytes()).unwrap();
    assert_ne!(first.epoch, second.epoch);
    assert_ne!(first.generation(1), second.generation(1));
}
