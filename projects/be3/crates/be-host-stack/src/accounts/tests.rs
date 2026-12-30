use super::*;

mod browser_approval_finishes_the_hosts_login;
mod one_connection_carries_sign_in_and_account_requests;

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
