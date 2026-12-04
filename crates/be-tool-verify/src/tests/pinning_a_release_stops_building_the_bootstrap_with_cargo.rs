use super::super::bootstrap::set;

#[test]
fn pinning_a_release_stops_building_the_bootstrap_with_cargo() {
    let pins =
        "bootstrap_sha256_x86_64_unknown_linux_gnu='old'\n# a comment\nbootstrap_from='cargo'\n";
    let values = [(
        "bootstrap_sha256_x86_64_unknown_linux_gnu".to_owned(),
        "new".to_owned(),
    )];
    assert_eq!(
        set(pins, &values).unwrap(),
        "bootstrap_sha256_x86_64_unknown_linux_gnu='new'\n# a comment\n"
    );
}
