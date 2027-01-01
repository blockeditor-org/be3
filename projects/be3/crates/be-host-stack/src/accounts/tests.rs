use super::*;

mod a_sign_in_ends_at_once_when_the_gateway_refuses_it;
mod a_sign_in_ends_once_its_server_is_of_another_build;
mod a_sign_in_out_of_time_ends;
mod browser_approval_finishes_the_hosts_login;
mod one_connection_carries_sign_in_and_account_requests;
mod what_a_server_refuses_with_is_told_as_its_words_and_cut;

/// Approves the sign-in `code` at the server at `url` as the browser whose cookie is `cookie`.
pub(crate) fn approve(url: &str, cookie: &str, code: &str) {
    let agent = ureq::AgentBuilder::new().redirects(0).build();
    let page = agent
        .get(&format!("{url}/auth?code={code}"))
        .set("Cookie", cookie)
        .call()
        .unwrap()
        .into_string()
        .unwrap();
    let csrf = page
        .split("\"csrf\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    agent
        .post(&format!("{url}/auth/approve"))
        .set("Origin", url)
        .set("Cookie", cookie)
        .send_form(&[("csrf", csrf), ("code", code)])
        .unwrap();
}

/// Has the accounts at `path` take no more account.
pub(crate) fn refuse_accounts(path: &std::path::Path) {
    rusqlite::Connection::open(path)
        .and_then(|file| {
            file.execute_batch(
                "CREATE TRIGGER refused BEFORE INSERT ON saved_accounts
                 BEGIN SELECT RAISE(ABORT, 'refused'); END",
            )
        })
        .expect("the accounts refuse");
}

/// A sign-in begun, asked about until `until`.
fn begun(until: i64) -> Begun {
    Begun {
        login: be_block_protocol::BrowserLogin {
            code: "code".to_owned(),
            secret: be_block_protocol::Secret("secret".to_owned()),
            interval: 1,
            expires: 600,
        },
        until,
    }
}
