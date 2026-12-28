use be_wasm_stack_api::{Keeps, KeptOrganization, NotOpened};

use super::*;

/// A stack whose copy does not read ends by itself, with nothing to flush: stopping it waits for no
/// time to pass. What is removed for the next is what does not read, and only that: the file of
/// every organization stays while one's rows could go, and goes once it is no database.
#[test]
fn a_stack_whose_copy_does_not_read_stops_at_once_and_opens_once_started_over() {
    let harness = Harness::start();
    let directory = std::env::temp_dir().join(format!("be3-test-over-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).expect("a directory");
    let file = directory.join("be-refs.sqlite3");
    std::fs::write(&file, vec![7; 8192]).expect("no database");
    let config = || harness.config(directory.clone());

    crate::start(config());
    wait_until("failed to open", |shared| {
        (shared.failed.as_ref())
            .is_some_and(|failed| failed.why == NotOpened::Unreadable(Keeps::Organizations))
    });
    while !crate::stack()
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .running
        .ended()
    {
        std::thread::yield_now();
    }
    // No time passes on the clock its flush would wait by.
    let stopped = std::pin::pin!(crate::stop_and_tell());
    assert!(futures_util::FutureExt::now_or_never(stopped).is_some());

    let organization = Keeps::Organization(KeptOrganization {
        account: harness.account.into_bytes(),
        organization: harness.organization.into_bytes(),
    });
    crate::start_over(&config(), organization).expect("nothing is done");
    assert!(
        file.exists(),
        "the person was not asked about every organization"
    );
    crate::start_over(&config(), Keeps::Organizations).expect("the file goes");
    assert!(!file.exists());

    crate::start(config());
    wait_until("listed the roots", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    crate::start_over(&config(), Keeps::Organizations).expect("nothing is done");
    assert!(file.exists(), "it reads by now");
    let _ = std::fs::remove_dir_all(&directory);
}
