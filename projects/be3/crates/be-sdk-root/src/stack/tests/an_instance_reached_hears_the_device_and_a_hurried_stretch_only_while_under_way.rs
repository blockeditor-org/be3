use super::*;

/// An instance reached hears what the host last told of the device, each kind once, and a
/// hurried stretch only while one is under way: one that ended before it was reached is not
/// told, so it is never left hurried (`reach_through` starts these calls before any relayed
/// after).
#[test]
fn an_instance_reached_hears_the_device_and_a_hurried_stretch_only_while_under_way() {
    use be_wasm_host_types::Lifecycle;
    let mut told = Told::default();
    told.hear(Lifecycle::Rest {
        away: true,
        on_power: false,
    });
    told.hear(Lifecycle::Hurried);
    told.hear(Lifecycle::SavesHeld(true));
    told.hear(Lifecycle::Rest {
        away: false,
        on_power: true,
    });
    told.hear(Lifecycle::Background);
    assert_eq!(
        told.on_reach(),
        vec![
            Lifecycle::SavesHeld(true),
            Lifecycle::Rest {
                away: false,
                on_power: true,
            },
            Lifecycle::Hurried,
        ],
        "the last of each, then the stretch under way"
    );
    told.hear(Lifecycle::Unhurried);
    assert_eq!(
        told.on_reach(),
        vec![
            Lifecycle::SavesHeld(true),
            Lifecycle::Rest {
                away: false,
                on_power: true,
            },
        ],
        "a stretch that ended is not told"
    );
}
