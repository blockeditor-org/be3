use super::*;

#[test]
fn the_hosts_initial_and_changed_surroundings_reach_the_app() {
    let mut app = HeadlessApp::new("preferences", "Preferences", "1");
    let initial = Surroundings {
        preferences: Preferences {
            theme: ThemeKind::Light,
            motion: Motion::Instant,
            ..Default::default()
        },
        utc_offset: 3600,
    };
    let accept = HelloAccepted {
        host_name: "test host".to_owned(),
        surface: None,
        surroundings: initial,
    };
    app.accept(be_wasm_schema::decode(&be_wasm_schema::encode(&accept).unwrap()).unwrap())
        .unwrap();
    assert_eq!(host_preferences(), initial.preferences);
    assert_eq!(host_utc_offset(), initial.utc_offset);
    let changed = Surroundings {
        preferences: Preferences {
            theme: ThemeKind::EPaper,
            motion: Motion::Animated,
            ..Default::default()
        },
        utc_offset: -7200,
    };
    app.set_surroundings(decode(&encode(&changed)).unwrap())
        .unwrap();
    assert_eq!(host_preferences(), changed.preferences);
    assert_eq!(host_utc_offset(), changed.utc_offset);
}
