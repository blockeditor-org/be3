use super::*;

use be_block_graph::BlockParent;

/// A server restored from a backup numbers its changes from the backup on again: what changes
/// there under a number this device already read is read all the same.
#[test]
fn a_block_renamed_after_the_server_was_restored_from_a_backup_is_found_by_that_name() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let mut harness = Harness::start();
    let device = Device::online(&harness);
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    let rename = |device: &Device, block, name: &str| {
        let peer = std::sync::Arc::clone(&device.peer.borrow());
        device
            .runtime
            .block_on(peer.define(block, |metadata| {
                metadata.insert(&be_block_content::NAME, &name.to_owned())
            }))
            .expect("the other device renames the block");
    };
    let (team, plan) = device.runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        let plan = make_named(&peer, BlockParent::Block(team), "Plan").await;
        (team, plan)
    });
    let stored = harness.server.directory().join("metadata.sqlite");
    let backup = harness.server.directory().join("backup.sqlite");
    rusqlite::Connection::open(&stored)
        .and_then(|database| {
            database.busy_timeout(Duration::from_secs(10))?;
            database.execute("VACUUM INTO ?1", [backup.to_str()])
        })
        .expect("the server is backed up");
    harness.connect();
    for name in ["Plan one", "Plan two", "Plan three", "Plan four"] {
        rename(&device, plan, name);
    }
    finds("plan", &["Team/Plan four"]);
    is_listed(team);

    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    for left in ["metadata.sqlite-wal", "metadata.sqlite-shm"] {
        let _ = std::fs::remove_file(harness.server.directory().join(left));
    }
    std::fs::rename(&backup, &stored).expect("the backup takes the database's place");
    // As `be_server::backup::restore` does.
    rusqlite::Connection::open(&stored)
        .and_then(|database| {
            database.execute("UPDATE database_instance SET id = randomblob(16)", [])
        })
        .expect("the database is another");
    harness.start_server();
    retry_now();
    finds("plan", &["Team/Plan"]);
    is_listed(team);
    let device = Device::online(&harness);
    rename(&device, plan, "Plan anew");
    finds("plan", &["Team/Plan anew"]);
}
