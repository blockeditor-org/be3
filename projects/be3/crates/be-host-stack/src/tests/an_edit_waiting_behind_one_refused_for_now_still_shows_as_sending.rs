use be_block::{OrganizationPolicies, OrganizationPoliciesContent};
use be_sdk_type_guest::editor::FromEditor;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};

use super::*;
use be_type_database::database::Made;

/// The server refuses what waits as the organization is over its quota, which may pass: it goes
/// again. Neither that edit nor one sealed behind it since is told as not sent, which would show
/// until the person sent it twice: both are held once the quota is lifted.
#[test]
fn an_edit_waiting_behind_one_refused_for_now_still_shows_as_sending() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, DatabaseContent::CONTENT_TYPE);
    open(block, DatabaseContent::CONTENT_TYPE);
    let mut editor = Editor::<DatabaseContent>::attach(block);
    editor.wait("was sent the database", |_| true);
    editor.send(FromEditor::FollowLacking);
    flush_and_send();

    let row = |text: &str| {
        let value = DatabaseValue::String(text.to_owned());
        Database::add_row(Made::default(), [(Uuid::from_u128(1), value)]).1
    };

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    // Nothing of it compresses below the quota, and a new policy still fits.
    let large = (0..4096).map(|_| Uuid::new_v4().to_string());
    editor.operate(row(&large.collect::<String>()));
    editor.until("the row is lacking", |editor| {
        editor.mirror.lacking().len() == 1
    });
    flush();
    wait_until("sealed the row on the device", |shared| shared.waiting == 1);
    let runtime = runtime();
    let (admin, policies) = runtime.block_on(with_policy(
        &harness,
        &OrganizationPolicies::set_storage_quota(Some(48 * 1024)),
    ));
    harness.relay().offline(false);
    retry_now();
    wait_until("refused the row for the quota", |shared| {
        let refused = |outcome: &String| outcome.contains("OverQuota");
        shared.waiting == 1 && !shared.draining && shared.progress.last_drain.iter().any(refused)
    });
    editor.operate(row("two"));
    flush();
    wait_until("sealed the second row", |shared| {
        shared.waiting == 2 && !shared.draining
    });

    runtime.block_on(async {
        let head = admin.summary(policies).await.expect("they are there").head;
        let unlimited = OrganizationPoliciesContent::default();
        let saved = admin.save(policies, &unlimited, head).await;
        saved.expect("the quota is lifted");
    });
    harness.relay().offline(true);
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    harness.relay().offline(false);
    retry_now();
    editor.until("both are held", |editor| editor.mirror.lacking().is_empty());
}
