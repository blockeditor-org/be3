use be_wasm_stack_api::{Keeps, KeptOrganization, NotOpened};

use super::*;

/// What a newer build keeps stays for an update to read, whatever the person was asked about.
#[test]
fn a_stack_whose_copy_is_a_newer_builds_says_so_and_never_starts_over() {
    let harness = Harness::start();
    let directory = std::env::temp_dir().join(format!("be3-test-newer-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).expect("a directory");
    let file = directory.join("be-refs.sqlite3");
    let newer = be_lib_sqlite_schema::open(&file).expect("a database");
    newer
        .pragma_update(None, "user_version", 99)
        .expect("a newer build's");
    drop(newer);

    crate::start(harness.config(directory.clone()));
    wait_until("failed to open", |shared| {
        (shared.failed.as_ref())
            .is_some_and(|failed| failed.why == NotOpened::Newer(Keeps::Organizations))
    });
    let organization = Keeps::Organization(KeptOrganization {
        account: harness.account.into_bytes(),
        organization: harness.organization.into_bytes(),
    });
    for keeps in [organization, Keeps::Organizations] {
        crate::start_over(&harness.config(directory.clone()), keeps).expect_err("it stays");
        assert!(file.exists());
    }
    let _ = std::fs::remove_dir_all(&directory);
}
