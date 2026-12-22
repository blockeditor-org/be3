use super::*;

/// `be BLOCK host` holds its account's directory of the organization: a second one on this
/// machine is refused with a reason before it starts, until the first lets go of it.
#[test]
fn a_second_be_host_of_an_organization_is_refused() {
    let directory = std::env::temp_dir().join(format!("be-host-held-{}", Uuid::new_v4().simple()));
    let first = crate::session::hold_host_data(&directory).expect("the first holds it");
    let error = crate::session::hold_host_data(&directory).expect_err("a second one is refused");
    assert!(
        error.contains(
            "another `be ... host` of this account and organization runs on this machine"
        ),
        "{error}"
    );
    drop(first);
    crate::session::hold_host_data(&directory).expect("the next holds it");
    let _ = std::fs::remove_dir_all(&directory);
}
