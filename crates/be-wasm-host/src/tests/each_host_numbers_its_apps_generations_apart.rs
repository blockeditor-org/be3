use super::*;

/// Each host takes a number of its own as its spawner makes it, which its app's texture
/// generations are above (`Host::epoch`): an app started again on a new host never shows a
/// generation the one before showed, though each app numbers its own textures from one.
#[test]
fn each_host_numbers_its_apps_generations_apart() {
    let (first, second) = (
        Host::pure().expect("a host starts"),
        Host::pure().expect("a host starts"),
    );
    assert_ne!(first.epoch, second.epoch);
    assert_ne!(first.epoch << 32 | 1, second.epoch << 32 | 1);
}
