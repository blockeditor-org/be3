use super::*;

use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};
use be_host_stack::instance::{Core, CoreStart};

use be_wasm_stack_api::{CoreCommand, CoreView, Keeps, NotOpened, Opening};

use crate::instance::InstanceCore;

mod a_dev_workspace_shows_a_new_accounts_phrase_unless_a_token_signed_it_in;
mod a_guests_settings_at_the_root_are_its_own;
mod a_link_the_host_was_opened_at_opens_as_its_address_names;
mod a_root_listing_the_server_refuses_is_said_rather_than_waited_for;
mod a_run_without_a_ui_ended_mid_load_leaves_the_account_open;
mod a_session_the_server_refuses_to_make_is_said_rather_than_waited_for;
mod a_stack_started_anew_is_no_guests_until_said;
mod nothing_is_started_over_for_a_failure_that_passes;
mod the_open_organization_publishes_what_its_editors_watch_of_the_account;
mod the_stack_stops_for_another_account_once_the_apps_put_away_what_they_hold;
mod two_runs_in_a_row_ended_mid_work_start_on_the_account_list;

/// A device's directory where the account of `harness` is kept, signed in and open.
fn kept_account(harness: &be_host_testing::Harness) -> std::path::PathBuf {
    let data = std::env::temp_dir().join(format!("be3-test-core-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&data).expect("a directory");
    let account = SavedAccount {
        server: ServerLocation::Remote(harness.url().to_owned()),
        id: harness.account(),
        email: String::new(),
        name: "Counter".to_owned(),
        token: harness.token().to_owned(),
        last_organization_id: Some(harness.organization()),
        authorization: None,
    };
    let kept = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    kept.save_account(&account).expect("the account is kept");
    kept.set_identity(&account, harness.identity())
        .expect("its keys are kept");
    let organization = be_block_protocol::Organization {
        id: harness.organization(),
        name: "Counters".to_owned(),
        kind: be_block_protocol::OrganizationKind::Personal,
        role: be_block_protocol::OrganizationRole::Administrator,
        escrows: Vec::new(),
    };
    kept.set_last_organization(&account, account.last_organization_id)
        .expect("its organization is kept");
    kept.set_last_organization_details(&account, &organization)
        .expect("its organization is kept");
    kept.set_active_account(&account)
        .expect("it is the active account");
    kept.mark_clean().expect("the clean end is kept");
    data
}

fn started(data: &std::path::Path, device_name: String) -> Box<dyn Core> {
    let mut core =
        InstanceCore::open(data.to_str().expect("a path in text"), false).expect("the core opens");
    core.start(CoreStart {
        dev_workspace: None,
        device: Default::default(),
        device_name,
        desktop: false,
    });
    core
}

/// Steps `core` until what its session waits for is `ready`.
fn opens(core: &mut Box<dyn Core>, ready: impl Fn(Option<&Opening>) -> bool) -> CoreView {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        core.step(&mut |_, _| false);
        if let Some(view) = core.view()
            && ready(view.opening.as_ref())
        {
            return view;
        }
        assert!(std::time::Instant::now() < deadline, "it never got there");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
