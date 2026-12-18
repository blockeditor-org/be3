use super::*;

/// Beside a seeded store, async code that reads the current outside outside a store job would
/// draw from the system unnoticed; in a debug build the read is caught.
#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "the server read the outside outside a store job")
)]
fn a_read_of_the_outside_beside_a_seeded_store_outside_a_job_is_caught() {
    let directory = std::env::temp_dir().join(format!("be-server-seeded-{}", Uuid::new_v4()));
    let store = ServerStore::open_with(
        &directory,
        crate::store::StorageLimits::DEFAULT,
        None,
        crate::outside::Outside::seeded(1, 0),
    )
    .unwrap();
    // Inside a job, the store's is current.
    let _ = crate::outside::scoped(store.outside(), || crate::outside::current().uuid());
    let _ = crate::outside::current();
}
