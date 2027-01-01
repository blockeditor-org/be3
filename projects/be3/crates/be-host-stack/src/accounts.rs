use be_block_client::{ClientError, Connection, ask};
use be_block_content::metadata::clip_name;
use be_block_protocol::{Authenticated, ErrorCode, Invitation, LinkKind, Organization, server};
use be_wasm_password::Password;
use be_wasm_stack_api::{ServerError, SignInFailed};
use uuid::Uuid;

#[derive(Clone)]
pub struct Session {
    pub account: Uuid,
    pub email: String,
    pub display_name: String,
    pub token: String,
}

/// Leaves out the token, so no log ever holds it.
impl std::fmt::Debug for Session {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Session")
            .field("account", &self.account)
            .field("email", &self.email)
            .field("display_name", &self.display_name)
            .field("token", &"..")
            .finish()
    }
}

#[derive(Debug, Default)]
pub struct AccountError {
    pub message: String,
    pub invalid_token: bool,
    /// The gateway in front of the server refused this device's token for it, or wants one.
    pub gateway: bool,
    /// The server runs another build.
    pub other_build: bool,
    /// Asked again later, it may go well: the server was not reached, or had no time for it.
    pub passing: bool,
}

/// Whether what failed with `error` may go well asked again (`AccountError::passing`).
fn passes(error: &ClientError) -> bool {
    error.is_unreachable()
        || matches!(
            error,
            ClientError::Unanswered
                | ClientError::Refused(ErrorCode::SlowDown | ErrorCode::Storage, _)
        )
}

impl AccountError {
    /// One the person is told as `message`, and nothing else is to be done about.
    pub fn said(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    /// Why what was asked before there is an account failed.
    fn signing_in(error: ClientError) -> Self {
        Self {
            passing: passes(&error),
            gateway: matches!(error, ClientError::Gateway { .. }),
            other_build: matches!(error, ClientError::Incompatible { .. }),
            ..Self::said(told(error))
        }
    }

    /// It as why signing in at the server at `address` failed.
    pub fn signing_in_at(self, address: &str) -> SignInFailed {
        SignInFailed {
            server: Some(address.to_owned()),
            gateway: self.gateway,
            error: self.of(address),
        }
    }

    /// It as the person is told, of the server at `address`.
    pub fn of(self, address: &str) -> ServerError {
        ServerError {
            why: self.message,
            other_build: self.other_build.then(|| address.to_owned()),
        }
    }
}

impl From<ClientError> for AccountError {
    fn from(error: ClientError) -> Self {
        let invalid_token = matches!(
            error,
            ClientError::Refused(
                ErrorCode::InvalidCredentials | ErrorCode::NotAuthenticated,
                _
            )
        );
        let gateway = matches!(error, ClientError::Gateway { .. });
        let other_build = matches!(error, ClientError::Incompatible { .. });
        let passing = passes(&error);
        let message = match error {
            ClientError::Refused(_, message) => message,
            ClientError::Gateway { .. }
            | ClientError::Incompatible { .. }
            | ClientError::NoBuild(_) => told(error),
            other => other.to_string(),
        };
        Self {
            message,
            invalid_token,
            gateway,
            other_build,
            passing,
        }
    }
}

impl std::fmt::Display for AccountError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub use be_block_client::{server_address, socket_url};

/// The server this build offers a new account (`be_lib_build_id::DefaultServer`), if any.
pub fn default_server() -> Option<be_lib_build_id::DefaultServer> {
    let mut server = be_lib_build_id::metadata().ok()?.default_server.clone()?;
    server.api_url = server_address(&server.api_url);
    Some(server)
}

fn session_of(
    Authenticated {
        account,
        email,
        display_name,
        token,
        ..
    }: Authenticated,
) -> Session {
    Session {
        account,
        email,
        display_name,
        token: token.0,
    }
}

/// The page to sign in at in a browser, and the code it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserLogin {
    pub code: String,
    pub url: String,
}

/// A browser sign-in begun at a server.
#[derive(Clone)]
pub struct Begun {
    pub login: be_block_protocol::BrowserLogin,
    /// When its server has surely let go of it, in milliseconds since 1970.
    pub until: i64,
}

pub enum LoginEvent {
    /// The server began a browser sign-in.
    Begun(Begun),
    Finished(Result<Session, AccountError>),
}

/// The most of a server's own words the person is told, in characters.
const MOST_SAID: usize = 200;

/// `message`, which a server sent, as the person is told it: as the server's words, not this app's.
fn servers_words(message: &str) -> String {
    let mut words: String = message.chars().take(MOST_SAID).collect();
    if words.len() < message.len() {
        words.push('…');
    }
    format!("The server says: {words}")
}

/// Why an account was not added, for the person who adds it.
fn told(error: ClientError) -> String {
    match error {
        ClientError::Gateway { token: true } => {
            "The gateway token isn’t right. Check it and try again.".to_owned()
        }
        ClientError::Gateway { token: false } => "This server needs a gateway token.".to_owned(),
        ClientError::Incompatible { .. } => {
            eprintln!("be-host: {error}");
            be_wasm_stack_api::OTHER_BUILD.to_owned()
        }
        ClientError::NoBuild(_) => {
            eprintln!("be-host: {error}");
            crate::NO_BUILD.to_owned()
        }
        ClientError::Refused(_, message) => servers_words(&message),
        error if error.is_unreachable() => {
            "The server can’t be reached. Check its address and your connection, then try again."
                .to_owned()
        }
        _ => "The server gave an answer this app can’t read. Try again later.".to_owned(),
    }
}

/// Signs in with a token the server issued another way: a test's server hands one to each
/// device of an account (projects/be3/crates/be-host-tests).
pub async fn token_login(server_url: String, token: String) -> Result<Session, AccountError> {
    let (connection, authenticated) = crate::link::connect(&server_url, &token).await?;
    let mut session = session_of(authenticated);
    session.token = token;
    crate::link::adopt(&server_url, &session.token, session.account, connection).await;
    Ok(session)
}

/// How often a browser sign-in is polled while nobody asks to check now. A poll at once is
/// `browser_login`'s `check_now`; neither polls sooner than the server's interval.
pub const LOGIN_POLL_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// Signs in through the browser: begins a sign-in with a one-shot call and tells `notify` of it,
/// unless `begun` before, and polls it until the person approves or denies
/// it there, or it is out of time. One `begun` before is polled only once asked to. Polls come
/// every `LOGIN_POLL_EVERY`, and as soon as the server allows after each `check_now`, which gives
/// up on a poll not answered yet: a page frozen meanwhile may never hear it, and the server answers
/// an approval again. A poll the server finds too soon slows them down
/// (RFC 8628). The approval names the account and carries its token, so nothing is left to fail
/// once it is heard. `gateway` is the token given for the gateway in front of the server, if one
/// was (`be_block_client::call_once`).
pub async fn browser_login(
    server_url: String,
    gateway: Option<String>,
    begun: Option<Begun>,
    notify: impl FnOnce(Begun),
    mut check_now: tokio::sync::mpsc::UnboundedReceiver<()>,
    cancelled: futures_util::future::BoxFuture<'static, ()>,
) -> Result<Session, AccountError> {
    use be_block_protocol::{BrowserLoginState, DeviceLoginAnswer, DeviceLoginStep};
    use futures_util::future::{Either, select};
    use std::time::Duration;
    let step = |step: DeviceLoginStep| {
        be_block_client::call_once(&server_url, gateway.as_deref(), move |peer| {
            server::client::device_login(peer, step)
        })
    };
    let login = async {
        let resumed = begun.is_some();
        let Begun {
            login: begun,
            until,
        } = match begun {
            Some(begun) => begun,
            None => match step(DeviceLoginStep::Begin).await {
                Ok(DeviceLoginAnswer::Begun(login)) => {
                    // An approval lasts as long again as the sign-in waited for it did.
                    let lasts = 2 * 1000 * i64::from(login.expires);
                    let until = be_block_commit::now_milliseconds() + lasts;
                    let begun = Begun { login, until };
                    notify(begun.clone());
                    begun
                }
                Ok(DeviceLoginAnswer::Polled(_) | DeviceLoginAnswer::Ended) => {
                    return Err(AccountError::signing_in(ClientError::Unexpected));
                }
                Err(error) => return Err(AccountError::signing_in(error)),
            },
        };
        let clock = be_block_client::Clock::real();
        let mut interval = Duration::from_secs(u64::from(begun.interval.max(1)));
        // By the wall's time, which goes on while a page is frozen.
        let left = || {
            let left = until - be_block_commit::now_milliseconds();
            Duration::from_millis(u64::try_from(left).unwrap_or(0))
        };
        // One gone on with waits to be asked about, or to run out of time.
        let (mut next, mut allowed) = match resumed {
            true => (clock.now() + left(), clock.now()),
            false => (
                clock.now() + LOGIN_POLL_EVERY.max(interval),
                clock.now() + interval,
            ),
        };
        let ran_out = || {
            Err(AccountError::said(
                "The sign-in ran out of time. Start it again.",
            ))
        };
        loop {
            // The next poll: at its turn, or once asked for and allowed.
            select(
                Box::pin(clock.sleep_until(next)),
                Box::pin(asked(&mut check_now, &clock, allowed)),
            )
            .await;
            if left().is_zero() {
                return ran_out();
            }
            let now = clock.now();
            (next, allowed) = (now + LOGIN_POLL_EVERY.max(interval), now + interval);
            let answered = select(
                Box::pin(step(DeviceLoginStep::Poll {
                    code: begun.code.clone(),
                    secret: begun.secret.clone(),
                })),
                Box::pin(asked(&mut check_now, &clock, allowed)),
            )
            .await;
            let answer = match answered {
                Either::Left((answer, _)) => Some(answer),
                Either::Right(_) => None,
            };
            let Some(answer) = answer else {
                next = clock.now();
                continue;
            };
            match answer {
                Ok(DeviceLoginAnswer::Polled(BrowserLoginState::Pending)) => {}
                Ok(DeviceLoginAnswer::Polled(BrowserLoginState::Approved(authenticated))) => {
                    return Ok(session_of(authenticated));
                }
                Ok(DeviceLoginAnswer::Polled(BrowserLoginState::Denied)) => {
                    return Err(AccountError::said("The sign-in was denied in the browser."));
                }
                Ok(DeviceLoginAnswer::Polled(BrowserLoginState::Expired)) => {
                    return ran_out();
                }
                Ok(DeviceLoginAnswer::Begun(_) | DeviceLoginAnswer::Ended) => {
                    return Err(AccountError::signing_in(ClientError::Unexpected));
                }
                Err(ClientError::Refused(ErrorCode::SlowDown, _)) => {
                    interval += Duration::from_secs(5);
                    allowed = now + interval;
                    next = allowed;
                }
                // The gateway's refusal is told below: no poll after it is let past either.
                Err(ClientError::Disconnected(_) | ClientError::TimedOut(_)) => {}
                Err(error) => return Err(AccountError::signing_in(error)),
            }
        }
    };
    match select(Box::pin(login), cancelled).await {
        Either::Left((result, _)) => result,
        Either::Right(_) => Err(AccountError::said("Sign-in cancelled")),
    }
}

/// Waits until `check_now` is asked and the poll it asks for is `allowed`: for good once nobody
/// can ask any more.
async fn asked(
    check_now: &mut tokio::sync::mpsc::UnboundedReceiver<()>,
    clock: &be_block_client::Clock,
    allowed: std::time::Duration,
) {
    match check_now.recv().await {
        Some(()) => clock.sleep_until(allowed).await,
        None => std::future::pending().await,
    }
}

pub(crate) async fn authenticated(
    server_url: &str,
    token: String,
) -> Result<std::sync::Arc<Connection>, AccountError> {
    Ok(
        crate::link::signed_in(server_url, &token, &be_block_client::Clock::real())
            .await?
            .connection,
    )
}

/// What `read` answers on the account's connection, asked once more on a new connection when the
/// one it was asked on closed under it. The stack shares that connection and closes it as it
/// stops (`link::signed_in`, `worker::run`), so a read begun as an organization is left (the
/// organizations listed for the next) would otherwise fail with "the connection closed". Only
/// reads go through here: a write cut that way may have been carried.
async fn read_signed_in<T, F>(
    server_url: &str,
    token: &str,
    read: impl Fn(crate::link::Link) -> F,
) -> Result<T, AccountError>
where
    F: std::future::Future<Output = Result<T, ClientError>>,
{
    let clock = be_block_client::Clock::real();
    let link = crate::link::signed_in(server_url, token, &clock).await?;
    let connection = std::sync::Arc::clone(&link.connection);
    match read(link).await {
        Err(error) if error.is_unreachable() && connection.is_closed() => {
            Ok(read(crate::link::signed_in(server_url, token, &clock).await?).await?)
        }
        answer => Ok(answer?),
    }
}

/// The server's notices in a mailbox, by message id, oldest first.
pub fn notices_in(mailbox: Vec<be_block_protocol::Message>) -> Vec<(u64, String)> {
    mailbox
        .into_iter()
        .filter_map(|message| match (message.from, message.letter) {
            (None, be_block_protocol::Letter::Notice(text)) => Some((message.id, text)),
            _ => None,
        })
        .collect()
}

/// The server's notices in the account's mailbox (`Query::Mailbox`), by message id, whether or not
/// an organization is open.
pub async fn account_notices(
    server_url: String,
    token: String,
) -> Result<Vec<(u64, String)>, AccountError> {
    let mailbox = read_signed_in(&server_url, &token, |link| async move {
        be_block_client::contacts::mailbox(&link.connection).await
    })
    .await?;
    Ok(notices_in(mailbox))
}

/// Deletes an account notice from the mailbox for the account's every device. The server
/// refuses it in its first week, when only this device hides it
/// (`notices::dismiss`).
pub async fn dismiss_account_notice(
    server_url: String,
    token: String,
    id: u64,
) -> Result<(), AccountError> {
    let connection = authenticated(&server_url, token).await?;
    Ok(ask(be_block_protocol::write::<(), _>(
        &connection,
        None,
        be_block_protocol::Op::DeleteMessage(id),
    ))
    .await?)
}

/// Ends the session `token` names; with `push_address`, this device's push endpoint, the
/// account forgets it in every organization too.
pub async fn logout(
    server_url: String,
    token: String,
    push_address: Option<String>,
) -> Result<(), AccountError> {
    let connection = authenticated(&server_url, token.clone()).await?;
    crate::link::forget(&server_url, &token).await;
    ask(be_block_protocol::write::<(), _>(
        &connection,
        None,
        be_block_protocol::Op::RevokeToken(push_address),
    ))
    .await?;
    Ok(())
}

pub async fn organizations(
    server_url: String,
    token: String,
) -> Result<Vec<Organization>, AccountError> {
    read_signed_in(&server_url, &token, |link| async move {
        ask(be_block_protocol::read::<Vec<Organization>, _>(
            &link.connection,
            None,
            be_block_protocol::Query::Organizations,
        ))
        .await
    })
    .await
}

/// Makes a company organization as `me`, who signs the root of its access log.
pub async fn create_organization(
    server_url: String,
    token: String,
    me: Me,
    name: String,
) -> Result<Organization, AccountError> {
    let connection = authenticated(&server_url, token).await?;
    Ok(
        be_block_client::contacts::create_organization(&connection, &me.secret(), me.account, name)
            .await?,
    )
}

#[derive(Clone, Debug)]
pub struct Me {
    pub account: Uuid,
    pub identity: [u8; 32],
    pub display_name: String,
    pub email: String,
}

impl Me {
    pub fn secret(&self) -> be_block_keys::RecoverySecret {
        be_block_keys::RecoverySecret::from_bytes(self.identity)
    }

    pub fn card(&self) -> be_block_keys::ContactCard {
        be_block_client::contacts::card(
            self.account,
            &self.secret(),
            &self.display_name,
            &self.email,
        )
    }
}

/// An invitation into an organization, as the invited account reads it.
#[derive(Clone, Debug)]
pub struct Invited {
    pub organization_name: String,
    pub invitation: Invitation,
    /// Who invited them: the name and email on the inviter's card, opened with the code.
    pub inviter: String,
}

/// How a person is named from their card: their name, and their email when it has one.
fn named(card: &be_block_keys::ContactCard) -> String {
    let name = clip_name(&card.display_name);
    match card.email.is_empty() {
        true => name.to_owned(),
        false => format!("{name} ({})", clip_name(&card.email)),
    }
}

/// The invitation `code` opens; a contact link's code is refused as not one
/// (`contacts::Expected`).
pub async fn invitation(
    server_url: String,
    token: String,
    code: be_block_keys::InviteCode,
) -> Result<Invited, AccountError> {
    let code = &code;
    let (link, card) = read_signed_in(&server_url, &token, |link| async move {
        be_block_client::contacts::open_link(
            &link.connection,
            code,
            be_block_client::contacts::Expected::Invitation,
        )
        .await
    })
    .await?;
    let organization_name = clip_name(&link.organization_name).to_owned();
    Ok(Invited {
        organization_name,
        invitation: invitation_of(link)?,
        inviter: named(&card),
    })
}

/// An invitation as anyone holding its link reads it before signing in: whose it is, into what,
/// and where it stands. An ended one names neither: its organization's name is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct InvitationPreview {
    pub organization_name: String,
    pub inviter: String,
    pub state: be_block_protocol::InvitationState,
}

/// Reads the invitation `code` opens at `server_url`, with no sign-in (a one-shot call).
pub async fn preview_invitation(
    server_url: String,
    code: be_block_keys::InviteCode,
) -> Result<InvitationPreview, AccountError> {
    let (preview, card) = be_block_client::contacts::preview_invitation(&server_url, &code)
        .await
        .map_err(AccountError::signing_in)?;
    Ok(InvitationPreview {
        organization_name: clip_name(&preview.organization_name).to_owned(),
        inviter: card.as_ref().map_or_else(|| "Someone".to_owned(), named),
        state: preview.state,
    })
}

/// Accepts the invitation `code` opens, refusing a contact link's; answers the organization
/// joined.
pub async fn accept_invitation(
    server_url: String,
    token: String,
    me: Me,
    code: be_block_keys::InviteCode,
) -> Result<Uuid, AccountError> {
    let connection = authenticated(&server_url, token).await?;
    let (link, _) = be_block_client::contacts::accept_link(
        &connection,
        &me.secret(),
        &me.card(),
        &code,
        be_block_client::contacts::Expected::Invitation,
        &crate::contact_pins(),
    )
    .await?;
    Ok(invitation_of(link)?.organization)
}

/// The invitation a link opened as one carries.
fn invitation_of(link: be_block_protocol::Link) -> Result<Invitation, AccountError> {
    match link.kind {
        LinkKind::Invitation(invitation) => Ok(invitation),
        LinkKind::Contact => Err(AccountError::said(
            "That is a contact link, not an invitation: open it from Contacts.",
        )),
    }
}

#[derive(Clone, PartialEq)]
pub struct AgentCredentials {
    pub name: String,
    pub server: String,
    pub organization: Uuid,
    pub token: String,
    pub phrase: String,
}

/// Leaves out the token and the recovery phrase, so no log ever holds them.
impl std::fmt::Debug for AgentCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AgentCredentials")
            .field("name", &self.name)
            .field("server", &self.server)
            .field("organization", &self.organization)
            .field("token", &"..")
            .field("phrase", &"..")
            .finish()
    }
}

impl AgentCredentials {
    /// The JSON object `be` reads from `BE3_AGENT_CREDENTIALS`. With `proxy` it holds no token
    /// but `"authentication": "proxy"`, for a proxy that adds the token itself
    /// (projects/be3/guides/hosting.md, Proxy account credentials).
    pub fn bundle(&self, proxy: bool) -> Password {
        let organization = self.organization.to_string();
        let (how, held) = match proxy {
            true => ("authentication", "proxy"),
            false => ("token", self.token.as_str()),
        };
        let fields = std::collections::BTreeMap::from([
            ("server", self.server.as_str()),
            ("organization", &organization),
            ("recovery_phrase", &self.phrase),
            (how, held),
        ]);
        // Room for it all, each byte escaped at its longest (`\u0000`), so the buffer never grows
        // and leaves a copy behind.
        let longest: usize = fields
            .iter()
            .map(|(name, value)| 6 * (name.len() + value.len()) + 6)
            .sum();
        let mut json = Vec::with_capacity(longest + 2);
        serde_json::to_writer(&mut json, &fields).expect("text always encodes as JSON");
        Password::new(json)
    }
}

/// What gives access is zeroed.
impl Drop for AgentCredentials {
    fn drop(&mut self) {
        drop(Password::from(std::mem::take(&mut self.token)));
        drop(Password::from(std::mem::take(&mut self.phrase)));
    }
}

#[derive(Clone, Debug, Default)]
pub struct Keys {
    pub account: Uuid,
    pub recovery: Option<be_block_keys::RecoveryPublic>,
    pub sealed: Vec<be_block_protocol::SealedKey>,
    pub logs: Vec<be_block_protocol::SignedLog>,
}

pub async fn keys(server_url: String, token: String) -> Result<Keys, AccountError> {
    let (
        account,
        be_block_protocol::RecoveryKey {
            public,
            sealed,
            logs,
            ..
        },
    ) = read_signed_in(&server_url, &token, |link| async move {
        let key = ask(
            be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
                &link.connection,
                None,
                be_block_protocol::Query::RecoveryKey,
            ),
        )
        .await?;
        Ok((link.account, key))
    })
    .await?;
    Ok(Keys {
        account,
        recovery: public.map(be_block_keys::RecoveryPublic),
        sealed,
        logs,
    })
}

/// Moves the account to `fresh` (`be_block_client::contacts::set_recovery_key`), resealing with
/// `old` everything sealed to it or for itself; with no `old`, only an account with nothing
/// sealed yet. The contacts' waiting key changes are followed first, checked against the
/// device's `pins`.
pub async fn set_recovery_key(
    server_url: String,
    token: String,
    account: Uuid,
    old: Option<be_block_keys::RecoverySecret>,
    fresh: be_block_keys::RecoverySecret,
    pins: std::collections::HashMap<Uuid, be_block_client::contacts::OwnContact>,
) -> Result<(), AccountError> {
    let connection = authenticated(&server_url, token).await?;
    be_block_client::contacts::set_recovery_key(&connection, account, old.as_ref(), &fresh, &pins)
        .await?
        .map_err(|_| AccountError::said(CANNOT_RESEAL))
}

/// Why a new phrase can't be taken on a device without the old one.
pub const CANNOT_RESEAL: &str = "This device cannot open what the old phrase sealed. Unlock this \
     account with the old phrase first, so the new one can seal it.";

/// How many answers that do not open a pairing tries before it ends: each is one online guess
/// at its code. A third party that can send answers can end a pairing this way, forcing a new
/// code; that is accepted, as the server can drop the pairing's messages anyway.
pub const PAIRING_ATTEMPTS: u32 = 5;

pub async fn pair(
    server_url: String,
    token: String,
    account: Uuid,
    code: String,
    device: String,
    cancelled: futures_util::future::BoxFuture<'static, ()>,
) -> Result<[u8; 32], AccountError> {
    let connection = authenticated(&server_url, token).await?;
    let mut paired = server::client::events(&connection);
    let (pairing, message) = be_block_keys::Pairing::start(&code, account.as_bytes());
    let payload = be_block_keys::PairingMessage::Request { message, device }.encode();
    let ask_again = || {
        ask(be_block_protocol::server::client::send(
            &connection,
            None,
            be_block_protocol::Target::Devices(None),
            payload.clone(),
        ))
    };
    ask_again().await?;
    // Not "typed wrong": the answers that did not open may be a third party's.
    let ended = || AccountError::said("Pairing didn't complete. Try again with a new code.");
    // Each answer is tried, and one that does not open (the code typed wrong, or a bogus one
    // the server path brought) asks again, the same question: the other device shows the
    // request again to type the code, and an answer to the first asking still opens. Each answer
    // tried is one guess at the code (`be_block_keys::Pairing`), so after `PAIRING_ATTEMPTS`
    // that do not open the pairing ends, and a new one takes a new code.
    let mut failed = 0;
    let reply = async {
        while let Some(heard) = paired.recv().await {
            let be_block_protocol::Event::Paired(heard) = heard else {
                continue;
            };
            let Ok(be_block_keys::PairingMessage::Reply { message, sealed }) =
                be_block_keys::PairingMessage::decode(&heard.payload)
            else {
                continue;
            };
            // A Reply that decodes counts as an attempt even when its SPAKE2 message is
            // malformed (`finish` fails), on purpose: whoever sent it spent a guess.
            let opened = pairing
                .finish(&message)
                .and_then(|key| key.open(&sealed))
                .ok()
                .map(zeroize::Zeroizing::new);
            if let Some(secret) = opened
                && let Ok(secret) = <[u8; 32]>::try_from(secret.as_slice())
            {
                return Ok(secret);
            }
            failed += 1;
            if failed >= PAIRING_ATTEMPTS {
                return Err(ended());
            }
            ask_again().await?;
        }
        Err(AccountError::from(ClientError::Disconnected(
            "the connection closed while waiting for another device".into(),
        )))
    };
    match futures_util::future::select(std::pin::pin!(reply), cancelled).await {
        futures_util::future::Either::Left((reply, _)) => reply,
        futures_util::future::Either::Right(_) => Err(AccountError::said("pairing was cancelled")),
    }
}

mod book;
pub mod notices;
mod store;

pub use book::{Answered, Book, Request, SigningIn, account_key, local_account, not_kept};
pub use store::{
    ACCOUNTS_FILE, AccountStore, Attached, Detached, PendingSignIn, SavedAccount, ServerLocation,
    Taking,
};

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod tests;
