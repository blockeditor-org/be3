use be_wasm_host_types::Lifecycle;

use super::*;

#[test]
fn a_root_takes_each_change_of_the_apps_lifecycle_and_waits_for_the_next() {
    let mut root = embedding();
    let mut time = 0;
    for change in [
        Lifecycle::Background,
        Lifecycle::Foreground,
        Lifecycle::Hurried,
        Lifecycle::Rest {
            away: true,
            on_power: false,
        },
    ] {
        for _ in 0..3 {
            time += 1;
            step(&mut root, time);
        }
        assert!(
            root.lifecycle_waits(),
            "the root waits to hear {change:?} of the app"
        );
        assert!(root.tell_lifecycle(change), "the root takes {change:?}");
    }
}
