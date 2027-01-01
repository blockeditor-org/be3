use super::*;

use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};
use be_host_stack::instance::{Core, CoreStart};

use be_wasm_stack_api::{CoreCommand, CoreView, Keeps, KeptOrganization, NotOpened, Opening};

use crate::instance::InstanceCore;

mod a_detach_goes_on_as_the_server_and_the_app_come_back;
mod a_detach_names_what_the_server_lost_and_goes_on_without_it;
mod a_detach_that_cannot_keep_the_files_says_why_and_is_tried_again;
mod a_dev_workspace_shows_a_new_accounts_phrase_unless_a_token_signed_it_in;
mod a_gateways_refusal_is_asked_about_though_the_kept_organizations_open;
mod a_guests_settings_at_the_root_are_its_own;
mod a_link_pasted_before_there_is_an_account_names_its_server;
mod a_link_that_waits_for_an_account_outlives_the_run;
mod a_link_the_host_was_opened_at_opens_as_its_address_names;
mod a_link_to_anothers_server_of_another_build_offers_no_update_of_this_app;
mod a_local_account_asked_for_twice_is_made_once;
mod a_local_account_is_attached_to_one_on_a_server;
mod a_local_account_whose_settings_are_listed_damaged_gets_no_others;
mod a_local_account_whose_settings_do_not_open_loses_nothing_to_starting_over;
mod a_profile_the_settings_name_that_is_nowhere_is_made_anew_and_said;
mod a_root_listing_the_server_refuses_is_said_rather_than_waited_for;
mod a_run_without_a_ui_ended_mid_load_leaves_the_account_open;
mod a_session_the_server_refuses_to_make_is_said_rather_than_waited_for;
mod a_session_the_settings_name_that_is_nowhere_is_made_anew;
mod a_sign_in_answered_is_kept_until_its_account_is;
mod a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again;
mod a_stack_started_anew_is_no_guests_until_said;
mod an_account_attached_is_let_go_of_once_all_is_sent_where_it_was_added;
mod an_account_detached_has_its_files_here_and_goes_on_alone;
mod an_account_is_closed_before_it_is_kept_as_being_attached;
mod an_accounts_only_organization_opens_by_itself;
mod an_attach_without_its_server_says_so_and_is_cancelled;
mod attaching_an_account_adds_no_second_section_of_the_files;
mod every_session_and_profile_the_settings_name_is_there_to_choose;
mod files_an_attach_cannot_bring_keep_their_account;
mod files_of_another_account_of_the_device_move_to_the_one_that_attaches;
mod nothing_is_made_beside_settings_that_may_open_later;
mod nothing_is_started_over_for_a_failure_that_passes;
mod settings_gone_for_good_are_made_anew;
mod the_open_organization_publishes_what_its_editors_watch_of_the_account;
mod the_sections_of_the_files_open_without_the_network;
mod the_stack_stops_for_another_account_once_the_apps_put_away_what_they_hold;
mod two_runs_in_a_row_ended_mid_work_start_on_the_account_list;
mod unsent_edits_of_the_account_attached_to_have_it_compared_again;
mod what_a_failing_server_does_not_list_is_not_made_anew;

/// A device's directory where the account of `harness` is kept, signed in and open.
fn kept_account(harness: &be_host_testing::Harness) -> std::path::PathBuf {
    kept_account_at(harness, harness.url().to_owned())
}

/// As `kept_account`, reaching the server at `url`.
fn kept_account_at(harness: &be_host_testing::Harness, url: String) -> std::path::PathBuf {
    let account = SavedAccount {
        server: ServerLocation::Remote(url),
        id: harness.account(),
        email: String::new(),
        name: "Counter".to_owned(),
        token: harness.token().to_owned(),
        last_organization_id: Some(harness.organization()),
    };
    kept(&account, harness.identity())
}

/// As `kept_account`, at a server whose store fails to list what lies at the root, with what keeps
/// the network to it up.
fn kept_account_without_roots(
    harness: &be_host_testing::Harness,
) -> (std::path::PathBuf, impl Sized) {
    use be_block_graph::BlockParent;
    use be_block_protocol::{Listing, Query};
    let relay = harness.server().relay();
    harness
        .server()
        .fail_reads(Some(std::sync::Arc::new(|query| {
            let listing = Listing::Children(BlockParent::Root);
            matches!(query, Query::List { listing: asked, .. } if *asked == listing)
        })));
    let data = kept_account_at(harness, format!("http://{}", relay.address()));
    (data, relay)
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
    };
    let data = kept(&account, IDENTITY);
    (account, data)
}

/// Stops `core`, opened in `data`, and its stack, then saves `content` in `block` of the local
/// `account` (`saved`).
fn stopped_over<C: be_block_content::BlockContent>(
    mut core: Box<dyn Core>,
    harness: &be_host_testing::Harness,
    data: &std::path::Path,
    account: &SavedAccount,
    block: Uuid,
    content: &C,
) {
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    saved(harness, data, account, block, content);
}

/// Saves `content` in `block` of the local `account` kept in `data`, whose stack doesn't run.
fn saved<C: be_block_content::BlockContent>(
    harness: &be_host_testing::Harness,
    data: &std::path::Path,
    account: &SavedAccount,
    block: Uuid,
    content: &C,
) {
    let config = be_host_stack::Config {
        local: true,
        server_url: String::new(),
        account: account.id,
        organization: account.id,
        identity: IDENTITY,
        ..harness.config(data.to_owned())
    };
    be_host_stack::testing::save_locally(&config, block, content);
}

/// Keeps the account of `harness`, signed in, beside those of the device's directory `data`.
fn online_beside(harness: &be_host_testing::Harness, data: &std::path::Path) -> SavedAccount {
    let account = SavedAccount {
        server: ServerLocation::Remote(harness.url().to_owned()),
        id: harness.account(),
        email: String::new(),
        name: "Counter".to_owned(),
        token: harness.token().to_owned(),
        last_organization_id: None,
    };
    let kept = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    kept.save_account(&account).expect("the account is kept");
    kept.set_identity(&account, harness.identity())
        .expect("its keys are kept");
    account
}

/// Steps `core` until its page says what attaching adds.
#[track_caller]
fn compared(core: &mut Box<dyn Core>) -> be_wasm_stack_api::Compared {
    use be_wasm_stack_api::{Attaching, Comparing};
    let done = |view: &CoreView| match &view.attaching {
        Some(Attaching {
            comparing: Comparing::Done(compared),
            ..
        }) => Some(compared.clone()),
        _ => None,
    };
    let view = opens(core, |view| done(view).is_some());
    assert_eq!(view.waits_for, Some(be_wasm_stack_api::CoreWait::Attach));
    assert_eq!(view.settings, None, "nothing of it shows yet");
    done(&view).expect("it is")
}

/// Steps `core` until its page says what detaching takes.
#[track_caller]
fn asks_to_detach(core: &mut Box<dyn Core>) -> be_wasm_stack_api::Leaves {
    let asks = |view: &CoreView| match &view.detaching {
        Some(be_wasm_stack_api::Detaching::Asks(leaves)) => Some(leaves.clone()),
        _ => None,
    };
    let view = opens(core, |view| asks(view).is_some());
    assert_eq!(view.waits_for, Some(be_wasm_stack_api::CoreWait::Detach));
    assert_eq!(view.settings, None, "nothing of it shows");
    asks(&view).expect("it does")
}

/// The accounts kept in `data`, and what `block` of the only one, a local account, holds.
#[track_caller]
fn alone_with(
    harness: &be_host_testing::Harness,
    data: &std::path::Path,
    block: Uuid,
) -> Option<String> {
    let store = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    assert!(store.detaching().is_none(), "nothing is left to do");
    let accounts = store.accounts().expect("they are read");
    let [account] = &accounts[..] else {
        panic!("one is kept: {accounts:?}");
    };
    assert_eq!(account.server, ServerLocation::Local);
    let identity = store.identity(account).expect("its keys are read");
    let config = be_host_stack::Config {
        local: true,
        server_url: String::new(),
        account: account.id,
        organization: account.id,
        identity: identity.expect("they are kept"),
        ..harness.config(data.to_owned())
    };
    let text: Option<be_type_text::TextContent> =
        be_host_stack::testing::saved_locally(&config, block);
    text.map(|text| be_type_text::TextBlock::text(&text))
}

/// Steps `core` until `done`.
#[track_caller]
fn until(core: &mut Box<dyn Core>, done: impl Fn() -> bool) {
    until_by(done, || {
        core.put_away(core.leaves());
        core.step(&mut |_, _| false);
    });
}

/// Does `step` until `done`.
#[track_caller]
fn until_by(done: impl Fn() -> bool, mut step: impl FnMut()) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !done() {
        step();
        assert!(std::time::Instant::now() < deadline, "it never got there");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Settings as a newer build writes them.
struct Newer;

impl be_block_content::BlockContent for Newer {
    const CONTENT_TYPE: Uuid = be_block::SettingsContent::CONTENT_TYPE;

    fn encode(&self) -> Vec<u8> {
        b"of another build".to_vec()
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// The settings `core` shows a session by, once it does.
#[track_caller]
fn settings_of(core: &mut Box<dyn Core>) -> Uuid {
    let settings = opens(core, |view| view.settings.is_some()).settings;
    settings.expect("they are shown").block
}

/// A new device's directory.
fn data_directory() -> std::path::PathBuf {
    let data = std::env::temp_dir().join(format!("be3-test-core-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&data).expect("a directory");
    data
}

/// A device's directory where `account`, of the keys `identity`, is kept, signed in and open.
fn kept(account: &SavedAccount, identity: [u8; 32]) -> std::path::PathBuf {
    let data = data_directory();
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
    be_host_stack::refs_in(&data)
        .and_then(|refs| refs.set_workspaces(&account.server.url(), account.id, &[organization]))
        .expect("its organizations are kept");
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

/// Steps `core`, which has no apps to wait for, until what it shows is `ready`.
#[track_caller]
fn opens(core: &mut Box<dyn Core>, ready: impl Fn(&CoreView) -> bool) -> CoreView {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut stands = None;
    loop {
        core.put_away(core.leaves());
        core.step(&mut |_, _| false);
        // None while nothing it shows changed.
        if let Some(view) = core.view() {
            if ready(&view) {
                return view;
            }
            stands = Some((view.opening, view.attaching, view.detaching));
        }
        assert!(
            std::time::Instant::now() < deadline,
            "it never got there: {stands:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
