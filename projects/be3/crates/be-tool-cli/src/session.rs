use std::{path::PathBuf, sync::Arc};

use be_block_client::{
    ClientError, Connection, Credentials, Peer, PeerConfig, authorize, http_url,
};
use be_block_store::FileStore;
use be_wasm_password::Password;
use uuid::Uuid;

pub const DEFAULT_SERVER: &str = "https://api.be3.pfg.pw";

#[derive(Clone)]
pub struct Settings {
    pub server: String,
    pub organization: Option<Uuid>,
    pub token: String,
    pub phrase: String,
    pub authorization: Option<String>,
    pub cache: PathBuf,
    /// The boat.dev sandbox a terminal host was installed for, as the credentials an app
    /// handed it say (`boat_id`): a fork of that sandbox, whose `BOAT_ID` differs, runs none.
    pub boat_id: Option<String>,
}

/// Leaves out the token, the recovery phrase and the authorization, so no log ever holds them.
impl std::fmt::Debug for Settings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Settings")
            .field("server", &self.server)
            .field("organization", &self.organization)
            .field("token", &"..")
            .field("phrase", &"..")
            .field("authorization", &self.authorization.as_ref().map(|_| ".."))
            .field("cache", &self.cache)
            .field("boat_id", &self.boat_id)
            .finish()
    }
}

impl Settings {
    pub fn from_env() -> Result<Self, String> {
        Self::from_values(|name| std::env::var(name).ok())
    }

    pub(crate) fn from_values(
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let env = |name: &str| {
            environment(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let bundle = env("BE3_AGENT_CREDENTIALS")
            .map(|text| {
                let value: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|_| "BE3_AGENT_CREDENTIALS must be a JSON object".to_owned())?;
                if !value.is_object() {
                    return Err("BE3_AGENT_CREDENTIALS must be a JSON object".to_owned());
                }
                for key in ["server", "organization", "recovery_phrase"] {
                    if value
                        .get(key)
                        .and_then(|value| value.as_str())
                        .is_none_or(|value| value.trim().is_empty())
                    {
                        return Err(format!(
                            "BE3_AGENT_CREDENTIALS needs a nonempty {key} string"
                        ));
                    }
                }
                if value.get("authentication").and_then(|v| v.as_str()) != Some("proxy")
                    && value
                        .get("token")
                        .and_then(|v| v.as_str())
                        .is_none_or(|v| v.trim().is_empty())
                {
                    return Err(
                        "BE3_AGENT_CREDENTIALS needs a token or authentication set to proxy"
                            .to_owned(),
                    );
                }
                Ok(value)
            })
            .transpose()?;
        let read = |name: &str| {
            let key = match name {
                "BE3_SERVER" => Some("server"),
                "BE3_ORGANIZATION" => Some("organization"),
                "BE3_TOKEN" => Some("token"),
                "BE3_RECOVERY_PHRASE" => Some("recovery_phrase"),
                _ => None,
            };
            if let (Some(bundle), Some(key)) = (&bundle, key) {
                return bundle[key].as_str().map(|value| value.trim().to_owned());
            }
            env(name)
        };
        let organization = match read("BE3_ORGANIZATION") {
            Some(text) => Some(
                Uuid::parse_str(&text)
                    .map_err(|_| "BE3_ORGANIZATION must be an organization id".to_owned())?,
            ),
            None => None,
        };
        let proxy = bundle
            .as_ref()
            .is_some_and(|v| v["authentication"] == "proxy");
        let token = if proxy {
            Some(String::new())
        } else {
            read("BE3_TOKEN")
        }
        .ok_or("set BE3_TOKEN to the token the app showed when it added this agent")?;
        let phrase = read("BE3_RECOVERY_PHRASE").ok_or(
            "set BE3_RECOVERY_PHRASE to the recovery phrase the app showed when it added this agent",
        )?;
        Ok(Self {
            server: read("BE3_SERVER").unwrap_or_else(|| DEFAULT_SERVER.to_owned()),
            organization,
            token,
            phrase,
            authorization: read("BE3_AUTHORIZATION"),
            cache: read("BE3_CACHE")
                .map(PathBuf::from)
                .or_else(|| {
                    read("XDG_CACHE_HOME")
                        .map(PathBuf::from)
                        .or_else(|| read("HOME").map(|home| PathBuf::from(home).join(".cache")))
                        .map(|cache| cache.join("be3").join("be"))
                })
                .ok_or("set BE3_CACHE to a directory be can keep the objects it reads in")?,
            boat_id: bundle
                .as_ref()
                .and_then(|bundle| bundle["boat_id"].as_str())
                .map(|id| id.trim().to_owned())
                .filter(|id| !id.is_empty()),
        })
    }

    /// Refuses a machine that is not the boat.dev sandbox the credentials were installed for,
    /// given its `BOAT_ID`; a machine that doesn't say passes.
    pub fn check_machine(&self, boat_id: Option<&str>) -> Result<(), String> {
        match (
            &self.boat_id,
            boat_id.map(str::trim).filter(|id| !id.is_empty()),
        ) {
            (Some(installed), Some(here)) if installed != here => Err(format!(
                "this is boat.dev sandbox {here}, not {installed}, which this terminal host was \
                 installed for: a fork runs no terminal of its own until one is connected to it"
            )),
            _ => Ok(()),
        }
    }

    fn credentials(&self) -> Credentials {
        if self.token.is_empty() {
            Credentials::Header
        } else {
            Credentials::Token(self.token.clone())
        }
    }
}

fn secure_or_local(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("ws://"))
    else {
        return true;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority
            .rsplit_once(':')
            .map_or(authority, |(host, _)| host),
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// Why no session with the server came about.
#[derive(Debug, PartialEq)]
pub struct Unconnected {
    pub why: String,
    /// The server runs another build, which only an update of either mends.
    pub other_build: bool,
}

impl From<String> for Unconnected {
    fn from(why: String) -> Self {
        Self {
            why,
            other_build: false,
        }
    }
}

impl From<Unconnected> for String {
    fn from(error: Unconnected) -> Self {
        error.why
    }
}

pub async fn connect(settings: &Settings) -> Result<Peer<FileStore>, String> {
    Ok(connect_to(settings, http_url(&settings.server)).await?)
}

pub async fn connect_live(settings: &Settings) -> Result<Peer<FileStore>, Unconnected> {
    connect_to(settings, be_block_client::socket_url(&settings.server)).await
}

async fn connect_to(settings: &Settings, url: String) -> Result<Peer<FileStore>, Unconnected> {
    if let Some(token) = &settings.authorization {
        authorize([(url.as_str(), token.as_str())]);
    }
    if !secure_or_local(&url) {
        return Err(format!(
            "{} is not https, so BE3_TOKEN would cross the network unencrypted",
            settings.server
        )
        .into());
    }
    let (connection, be_block_protocol::Authenticated { account, token, .. }) =
        Connection::connect(
            &url,
            &be_block_client::Clock::real(),
            &settings.credentials(),
        )
        .await
        .map_err(|error| Unconnected {
            other_build: matches!(error, ClientError::Incompatible { .. }),
            why: match error {
                ClientError::Refused(..) => format!(
                    "the server refused account authentication: {}",
                    explain(error)
                ),
                error => explain(error),
            },
        })?;
    let organization = match settings.organization {
        Some(organization) => organization,
        None => only_organization(&connection).await?,
    };
    let identity = identity(&connection, &settings.phrase).await?;
    Peer::signed_in(
        connection,
        account,
        token.0,
        PeerConfig::new(url, identity, settings.credentials()).organization(Some(organization)),
        FileStore::open(settings.cache.join(organization.simple().to_string())).map_err(
            |error| {
                format!(
                    "cannot keep objects in {}: {error}",
                    settings.cache.display()
                )
            },
        )?,
    )
    .await
    .map_err(|error| explain(error).into())
}

/// What hosts `block`, of `block_type`, as this account (`be BLOCK host`,
/// projects/be3/guides/apps/runtime.md, "Headless"): the account the token names, its organization
/// and its recovery secret, checked as `connect` checks them; and a directory of its own under
/// the cache to keep what it holds in.
pub async fn host_task(
    settings: &Settings,
    block: Uuid,
    block_type: Uuid,
) -> Result<(be_wasm_stack_api::HostTask, PathBuf), String> {
    let url = be_block_client::socket_url(&settings.server);
    if let Some(token) = &settings.authorization {
        authorize([(url.as_str(), token.as_str())]);
    }
    if !secure_or_local(&url) {
        return Err(format!(
            "{} is not https, so BE3_TOKEN would cross the network unencrypted",
            settings.server
        ));
    }
    let (connection, be_block_protocol::Authenticated { account, token, .. }) =
        Connection::connect(
            &url,
            &be_block_client::Clock::real(),
            &settings.credentials(),
        )
        .await
        .map_err(explain)?;
    let organization = match settings.organization {
        Some(organization) => organization,
        None => only_organization(&connection).await?,
    };
    let identity = identity(&connection, &settings.phrase).await?;
    connection.close();
    // By account too: two accounts of one organization on one machine each hold their own.
    let data_dir = settings
        .cache
        .join("host")
        .join(organization.simple().to_string())
        .join(account.simple().to_string());
    let task = be_wasm_stack_api::HostTask {
        server: settings.server.clone(),
        gateway: settings.authorization.clone().map(Password::from),
        token: Password::from(token.0),
        account,
        organization,
        identity: Password::new(identity.to_bytes().to_vec()),
        block,
        block_type,
    };
    Ok((task, data_dir))
}

/// Holds `data_dir` until the file it answers is dropped: a second `be ... host` of the account
/// and organization on this machine is refused here, before it starts, rather than numbering
/// edits beside the first (projects/be3/guides/blocks/host.md).
pub fn hold_host_data(data_dir: &std::path::Path) -> Result<std::fs::File, String> {
    let path = data_dir.join("host.lock");
    let file = std::fs::create_dir_all(data_dir)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)
        })
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(format!(
            "{} is in use: another `be ... host` of this account and organization runs on this machine; stop it first",
            data_dir.display()
        )),
        Err(std::fs::TryLockError::Error(error)) => {
            Err(format!("could not lock {}: {error}", path.display()))
        }
    }
}

async fn only_organization(connection: &Arc<Connection>) -> Result<Uuid, String> {
    let organizations =
        be_block_client::ask(be_block_protocol::read::<
            Vec<be_block_protocol::Organization>,
            _,
        >(
            connection, None, be_block_protocol::Query::Organizations
        ))
        .await
        .map_err(explain)?;
    match organizations.as_slice() {
        [only] => Ok(only.id),
        [] => Err("this account is not a member of any organization".to_owned()),
        several => Err(format!(
            "this account is in {} organizations; set BE3_ORGANIZATION to one of: {}",
            several.len(),
            several
                .iter()
                .map(|organization| format!("{} ({})", organization.id, organization.name))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

async fn identity(
    connection: &Arc<Connection>,
    phrase: &str,
) -> Result<be_block_keys::RecoverySecret, String> {
    let secret = be_block_keys::RecoveryPhrase::parse(phrase)
        .map_err(|error| format!("BE3_RECOVERY_PHRASE: {error}"))?
        .secret();
    let public = be_block_client::ask(
        be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
            connection,
            None,
            be_block_protocol::Query::RecoveryKey,
        ),
    )
    .await
    .map_err(explain)?
    .public;
    match public {
        Some(public) if public == secret.public().0 => Ok(secret),
        Some(_) => Err("BE3_RECOVERY_PHRASE is not this account's recovery phrase".to_owned()),
        None => Err("this account has no recovery phrase yet".to_owned()),
    }
}

/// What `be` tells the person, on standard error, of how each lowering whose write's answer was
/// lost ended since this was last asked (`Peer::take_lowerings`), as be-host does in a notice.
pub fn lowerings<S: be_block_store::ObjectStore>(peer: &Peer<S>) -> Vec<String> {
    peer.take_lowerings()
        .into_iter()
        .map(|lowering| {
            let (log, went_through) = match lowering {
                be_block_client::Lowering::WentThrough(log) => (log, true),
                be_block_client::Lowering::DidNotGoThrough(log) => (log, false),
            };
            let what = match log == peer.organization() {
                true => "who is in the organization".to_owned(),
                false => format!("who may open block {}", crate::blocks::short_of(log)),
            };
            match went_through {
                true => format!("a change to {what} went through after all"),
                false => format!(
                    "a change to {what} did not go through: look at {what} and make the change again"
                ),
            }
        })
        .collect()
}

pub fn explain(error: ClientError) -> String {
    match error {
        ClientError::Refused(_, message) => message,
        ClientError::Incompatible { ours, theirs } => format!(
            "this be is build {ours} and the server is build {theirs}; ./projects/be3/scripts/be runs the build https://be3.pfg.pw/live/be-release names, which each deploy points at the server's build (projects/be3/guides/tracker.md)"
        ),
        other => other.to_string(),
    }
}
