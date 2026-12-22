use super::*;

#[test]
fn an_unknown_layout_does_not_compile() {
    let unknown = KeyboardConfig {
        layout: "no-such-layout".to_owned(),
        ..KeyboardConfig::default()
    };

    assert!(Keyboard::new(&unknown).is_none());
}
