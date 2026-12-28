use super::*;

use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};
use be_host_stack::instance::{Core, CoreStart};

use be_wasm_stack_api::{CoreCommand, CoreView, Keeps, KeptOrganization, NotOpened, Opening};

use crate::instance::InstanceCore;

mod a_dev_workspace_shows_a_new_accounts_phrase_unless_a_token_signed_it_in;
mod a_guests_settings_at_the_root_are_its_own;
mod a_link_the_host_was_opened_at_opens_as_its_address_names;
mod a_local_account_whose_settings_do_not_open_loses_nothing_to_starting_over;
mod a_root_listing_the_server_refuses_is_said_rather_than_waited_for;
mod a_run_without_a_ui_ended_mid_load_leaves_the_account_open;
mod a_session_the_server_refuses_to_make_is_said_rather_than_waited_for;
mod a_session_the_settings_name_that_is_nowhere_is_made_anew;
mod a_stack_started_anew_is_no_guests_until_said;
mod nothing_is_started_over_for_a_failure_that_passes;
mod settings_gone_for_good_are_made_anew;
mod the_open_organization_publishes_what_its_editors_watch_of_the_account;
mod the_stack_stops_for_another_account_once_the_apps_put_away_what_they_hold;
mod two_runs_in_a_row_ended_mid_work_start_on_the_account_list;

/// A device's directory where the account of `harness` is kept, signed in and open.
fn kept_account(harness: &be_host_testing::Harness) -> std::path::PathBuf {
    let account = SavedAccount {
        server: ServerLocation::Remote(harness.url().to_owned()),
        id: harness.account(),
        email: String::new(),
        name: "Counter".to_owned(),
        token: harness.token().to_owned(),
        last_organization_id: Some(harness.organization()),
        authorization: None,
    };
    kept(&account, harness.identity())
}

/// The keys of `local`'s account.
const IDENTITY: [u8; 32] = [7; 32];

/// A local account and a device's directory where it is kept, signed in and open.
fn local() -> (SavedAccount, std::path::PathBuf) {
    // Its one organization goes by its own id.
    let id = Uuid::new_v4();
    let account = SavedAccount {
        server: ServerLocation::Local,
        id,
        email: String::new(),
        name: "Local".to_owned(),
        token: String::new(),
        last_organization_id: Some(id),
        authorization: None,
    };
    let data = kept(&account, IDENTITY);
    (account, data)
}

/// Stops `core` and its stack, then saves `content` in `block` of the local `account`.
fn stopped_over<C: be_block_content::BlockContent>(
    mut core: Box<dyn Core>,
    harness: &be_host_testing::Harness,
    account: &SavedAccount,
    block: Uuid,
    content: &C,
) {
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let config = be_host_stack::Config {
        local: true,
        server_url: String::new(),
        account: account.id,
        organization: account.id,
        identity: IDENTITY,
        ..harness.config(be_host_stack::instance::DATA.into())
    };
    be_host_stack::testing::save_locally(&config, block, content);
}

/// The settings `core` shows a session by, once it does.
#[track_caller]
fn settings_of(core: &mut Box<dyn Core>) -> Uuid {
    let settings = opens(core, |view| view.settings.is_some()).settings;
    Uuid::from_bytes(settings.expect("they are shown").block)
}

/// A device's directory where `account`, of the keys `identity`, is kept, signed in and open.
fn kept(account: &SavedAccount, identity: [u8; 32]) -> std::path::PathBuf {
    let data = std::env::temp_dir().join(format!("be3-test-core-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&data).expect("a directory");
    let kept = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    kept.save_account(account).expect("the account is kept");
    kept.set_identity(account, identity)
        .expect("its keys are kept");
    let organization = be_block_protocol::Organization {
        id: account.last_organization_id.expect("one is open"),
        name: "Counters".to_owned(),
        kind: be_block_protocol::OrganizationKind::Personal,
        role: be_block_protocol::OrganizationRole::Administrator,
        escrows: Vec::new(),
    };
    kept.set_last_organization(account, account.last_organization_id)
        .expect("its organization is kept");
    kept.set_last_organization_details(account, &organization)
        .expect("its organization is kept");
    kept.set_active_account(account)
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

/// Steps `core` until what it shows is `ready`.
#[track_caller]
fn opens(core: &mut Box<dyn Core>, ready: impl Fn(&CoreView) -> bool) -> CoreView {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut opening = None;
    loop {
        core.step(&mut |_, _| false);
        // None while nothing it shows changed.
        if let Some(view) = core.view() {
            if ready(&view) {
                return view;
            }
            opening = view.opening;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "it never got there: {opening:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
