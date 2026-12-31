use be_block_protocol::BrowserLoginState;

use super::*;

#[tokio::test]
async fn the_browser_authorization_requires_the_private_secret_and_answers_one_token() {
    let harness = Harness::configured(ServerConfig {
        sign_in_poll_interval: Duration::ZERO,
        ..ServerConfig::OPEN
    })
    .await;
    let (code, secret) = begin_session(&harness).await;
    let mut browser = Browser::default();
    let (status, page) = browser
        .submit(
            &harness,
            "/auth/register",
            "/auth/register",
            &[
                ("code", &code),
                ("invite", &harness.invite()),
                ("email", "ada@example.com"),
                ("display_name", "Ada"),
            ],
        )
        .await;
    assert_eq!(status, 303, "{page}");
    assert!(
        matches!(
            poll_login(&harness, &code, &secret).await,
            Ok(BrowserLoginState::Pending)
        ),
        "a sign-in finished before the browser approved it"
    );
    let (email_code, _) = harness.mailed_code("ada@example.com");
    let (status, page) = browser.enter_code(&harness, &email_code).await;
    assert_eq!(status, 303, "{page}");
    // Entering the code signs the browser in and returns it to the sign-in, which still waits
    // for the person to approve it.
    assert!(page.contains(&format!("/auth?code={code}")), "{page}");
    assert!(
        matches!(
            poll_login(&harness, &code, &secret).await,
            Ok(BrowserLoginState::Pending)
        ),
        "a sign-in finished before the browser approved it"
    );
    assert_eq!(
        browser
            .submit(
                &harness,
                &format!("/auth?code={code}"),
                "/auth/approve",
                &[("code", &code)]
            )
            .await
            .0,
        303
    );
    assert!(
        matches!(
            poll_login(&harness, &code, "wrong secret").await,
            Ok(BrowserLoginState::Expired)
        ),
        "a wrong secret read the sign-in"
    );
    let approved = poll_login(&harness, &code, &secret).await;
    let Ok(BrowserLoginState::Approved(Authenticated {
        token: be_block_protocol::Secret(token),
        email,
        ..
    })) = approved
    else {
        panic!("{approved:?}")
    };
    assert_eq!(email, "ada@example.com");
    // A device that did not hear the answer asks again, and hears the same.
    let again = poll_login(&harness, &code, &secret).await;
    assert!(
        matches!(&again, Ok(BrowserLoginState::Approved(again)) if again.token.0 == token),
        "the answer to a second poll was {again:?}"
    );
    assert!(harness.sign_in(&token).await.is_ok());
    // One that nobody waits for any more ends with that session, for who has the secret.
    for (tried, ends) in [("wrong secret", false), (&*secret, true)] {
        let step = DeviceLoginStep::End {
            code: code.clone(),
            secret: be_block_protocol::Secret(tried.to_owned()),
        };
        let ended = harness.once(|peer| server::client::device_login(peer, step));
        assert_eq!(ended.await, Ok(DeviceLoginAnswer::Ended));
        assert_eq!(harness.sign_in(&token).await.is_err(), ends, "with {tried}");
    }
    assert!(matches!(
        poll_login(&harness, &code, &secret).await,
        Ok(BrowserLoginState::Expired)
    ));
}
