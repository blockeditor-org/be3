use super::*;

/// A change that could not be kept is shown by what it keeps, in the person's words.
#[test]
fn a_change_names_what_it_keeps() {
    assert_eq!(
        Write::Keep {
            kept: Kept::Input,
            content: Vec::new()
        }
        .what(),
        "a setting"
    );
}
