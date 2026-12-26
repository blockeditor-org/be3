use super::*;

#[test]
fn the_hosts_initial_and_changed_preferences_reach_the_app() {
    let mut app = HeadlessApp::new("preferences", "Preferences", "1");
    let initial = Preferences {
        theme: ThemeKind::Light,
        motion: Motion::Instant,
        canvas_touch: Default::default(),
        text_scale: Default::default(),
    };
    let accept = HelloAccepted {
        host_name: "test host".to_owned(),
        surface: None,
        preferences: initial,
    };
    app.accept(be_wasm_schema::decode(&be_wasm_schema::encode(&accept).unwrap()).unwrap())
        .unwrap();
    assert_eq!(host_preferences(), initial);
    let changed = Preferences {
        theme: ThemeKind::EPaper,
        motion: Motion::Animated,
        canvas_touch: Default::default(),
        text_scale: Default::default(),
    };
    app.set_preferences(decode(&encode(&changed)).unwrap())
        .unwrap();
    assert_eq!(host_preferences(), changed);
}
