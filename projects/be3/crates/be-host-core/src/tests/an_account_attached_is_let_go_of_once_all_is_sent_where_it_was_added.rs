use be_host_stack::accounts::Attached;
use be_type_text::TextBlock;
use be_wasm_stack_api::{AttachedTo, OrganizationsListed};

use super::*;

/// A local account whose files were added to another is listed, saying so, until they are all
/// there. They are sent in that account's personal organization: while a company of it is open,
/// nothing is said of them.
#[test]
fn an_account_attached_is_let_go_of_once_all_is_sent_where_it_was_added() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let id = Uuid::new_v4();
    let local = SavedAccount {
        server: ServerLocation::Local,
        id,
        email: String::new(),
        name: "Local".to_owned(),
        token: String::new(),
        last_organization_id: Some(id),
    };
    let store = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    store.save_account(&local).expect("the account is kept");
    (store.set_identity(&local, IDENTITY)).expect("its keys are kept");
    let attached = Attached {
        local: id,
        to: (harness.url().to_owned(), harness.account()),
        stays: false,
    };
    store.set_attached(&[attached]).expect("it is kept");
    drop(store);
    let block = Uuid::now_v7();
    let words = TextBlock::of("not taken");
    saved(&harness, &data, &local, block, &words);

    let told = |view: &CoreView| {
        let mut rows = view.accounts.iter();
        let local = rows.find(|row| row.server.is_none());
        local.expect("it is listed").attached_to.clone()
    };
    let to = |stays| {
        let name = "Counter".to_owned();
        Some(AttachedTo { name, stays })
    };
    let mut core = started(&data, "Desk".to_owned());
    let mut view = opens(&mut core, |view| view.company && view.settings.is_some());
    until(&mut core, || {
        let status = be_host_stack::status();
        status.connected && status.waiting == 0 && !status.syncing
    });
    for _ in 0..100 {
        core.step(&mut |_, _| false);
        view = core.view().unwrap_or(view);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(told(&view), to(false));
    core.ask(CoreCommand::SwitchOrganization);
    let view = opens(&mut core, |view| {
        matches!(view.organizations.listed, OrganizationsListed::Loaded(_))
    });
    let OrganizationsListed::Loaded(listed) = view.organizations.listed else {
        unreachable!("they are listed");
    };
    let own = listed.into_iter().find(|row| row.name != "Counters");
    core.ask(CoreCommand::OpenOrganization(
        own.expect("it has its own").id,
    ));
    opens(&mut core, |view| !view.company && told(view) == to(true));
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
