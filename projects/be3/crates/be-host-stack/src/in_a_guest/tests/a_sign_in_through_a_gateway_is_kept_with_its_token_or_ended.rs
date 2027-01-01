use std::time::Duration;

use be_wasm_host_types::Lifecycle;
use be_wasm_stack_api::{CoreCommand, stack::embed as stack};

use super::the_stacks_instance_signs_in_through_a_gateway_that_wants_its_token::{
    TOKEN, gateway, sign_in,
};
use super::*;
use crate::accounts::{
    AccountStore,
    tests::{approve, refuse_accounts},
};

/// Through the gateway its first sign-in was given the token of, a device has the server let go of
/// the one cancelled, and of the one whose account it can't keep with the session that got; the
/// account it keeps is kept with the token, for the next run.
#[test]
fn a_sign_in_through_a_gateway_is_kept_with_its_token_or_ended() {
    be_lib_build_id::install("test");
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-gateway-ended-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let kept = directory.join("device");
    std::fs::create_dir_all(&kept).expect("the guest's directory is made");
    let accounts = kept.join("accounts.sqlite3");
    let store = be_server::ServerStore::open(directory.join("server")).expect("a store opens");
    let runtime = tokio::runtime::Runtime::new().expect("a runtime starts");
    let (ada, cookie) = runtime.block_on(async {
        let (profile, _) = store.register("ada@example.com", "Ada").await.unwrap();
        let session = store.browser_session(profile.account).await.unwrap();
        (profile.account, session)
    });
    let sessions = || {
        let sessions = runtime.block_on(store.account_sessions(ada, &cookie));
        let sessions = sessions.expect("the sessions are read").into_iter();
        sessions.filter(|session| session.kind == "app").count()
    };
    let before = sessions();
    let server = be_host_server::start_embedded_server_at(
        "127.0.0.1:0",
        directory.join("server"),
        be_server::ServerConfig {
            sign_in_poll_interval: Duration::ZERO,
            ..be_host_server::embedded_config(be_server::push::PushConfig::DEFAULT)
        },
    )
    .expect("a server starts");
    let address = server.url.split_once("://").expect("a url").1;
    let (url, passed) = gateway(address.parse().expect("an address"));
    let wait = || {
        (passed.recv_timeout(Duration::from_secs(60)))
            .expect("it is ended by the time its last connection is")
    };
    let approved = |served: &mut Served, view: &be_wasm_stack_api::CoreView| {
        let browser = view.signing_in.as_ref().and_then(|it| it.browser.as_ref());
        let code = &browser.expect("the server gave a sign-in").code;
        approve(&server.url, &format!("be3-account={cookie}"), code);
        let back = stack::lifecycle(&mut served.connection, Lifecycle::Foreground);
        served.answer(back);
    };

    drop(AccountStore::open(&accounts).expect("a store opens"));
    refuse_accounts(&accounts);
    let (mut served, view) =
        super::a_sign_in_approved_while_the_app_was_away_adds_its_account::started(&kept);
    let mut view = sign_in(&mut served, &view, &url, Some(TOKEN));
    let browser = view.signing_in.take().and_then(|it| it.browser);
    let code = browser.expect("the server gave a sign-in").code;
    let page = format!("{}/auth?code={code}", server.url);
    let waits = || {
        let page = ureq::get(&page).set("Cookie", &format!("be3-account={cookie}"));
        let page = page.call().expect("the page answers").into_string();
        let page = page.expect("it is read");
        !page.contains("This code is invalid or expired")
    };
    assert!(waits(), "the sign-in is there until it is cancelled");
    let cancelled = stack::ask_core(&mut served.connection, CoreCommand::CancelSignIn);
    served.answer(cancelled);
    while waits() {
        wait();
    }

    view = sign_in(&mut served, &view, &url, Some(TOKEN));
    approved(&mut served, &view);
    while view.sign_in_failed.is_none() {
        view = served.core(&view);
    }
    assert!(view.accounts.is_empty(), "{:?}", view.accounts);
    while sessions() > before {
        wait();
    }

    drop(served);
    rusqlite::Connection::open(&accounts)
        .and_then(|file| file.execute_batch("DROP TRIGGER refused"))
        .expect("the accounts take more");
    let (mut served, view) =
        super::a_sign_in_approved_while_the_app_was_away_adds_its_account::started(&kept);
    let mut view = sign_in(&mut served, &view, &url, Some(TOKEN));
    approved(&mut served, &view);
    while view.accounts.is_empty() {
        view = served.core(&view);
        assert_eq!(view.sign_in_failed, None);
    }
    drop(served);
    let device = AccountStore::open(&accounts).expect("a store opens");
    let [account] = &device.accounts().expect("they are read")[..] else {
        panic!("one account is kept");
    };
    assert_eq!(device.gateway(&account.server).as_deref(), Some(TOKEN));
    drop((device, server));
    let _ = std::fs::remove_dir_all(&directory);
}
