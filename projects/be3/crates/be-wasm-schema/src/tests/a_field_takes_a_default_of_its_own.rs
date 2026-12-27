use super::*;

#[test]
fn a_field_takes_a_default_of_its_own() {
    let defaults = Config {
        enabled: true,
        retries: 7,
    };
    let nothing = outermost(Wire::Empty, &[]);
    assert_eq!(bytes(&defaults), nothing);
    assert_eq!(decode::<Config>(&nothing), Ok(defaults));
    let changed = Config {
        enabled: false,
        retries: 0,
    };
    assert_eq!(decode::<Config>(&bytes(&changed)), Ok(changed));
}
