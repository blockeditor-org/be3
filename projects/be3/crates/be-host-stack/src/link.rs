use std::sync::Arc;

use be_block_client::{ClientError, Clock, Connection, Credentials};
use be_block_protocol::Authenticated;
use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

struct Held {
    socket: String,
    token: String,
    clock: Clock,
    link: Result<Link, Unreached>,
}

/// An attempt to connect that reached no server, for those who waited for it: each would wait as
/// long for an attempt of its own, one after the other.
struct Unreached {
    /// Which attempt of this process it was (`ATTEMPTS`).
    attempt: u64,
    why: ClientError,
}

/// How many attempts to connect ended so far without reaching the server.
static ATTEMPTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `error` for one more caller, if it says that the server was not reached.
fn unreached(error: &ClientError) -> Option<ClientError> {
    Some(match error {
        ClientError::TimedOut(what) => ClientError::TimedOut(what),
        ClientError::Gateway { token } => ClientError::Gateway { token: *token },
        ClientError::Incompatible { ours, theirs } => ClientError::Incompatible {
            ours: ours.clone(),
            theirs: theirs.clone(),
        },
        ClientError::Disconnected(why) => ClientError::Disconnected(why.clone()),
        _ => return None,
    })
}

#[derive(Clone)]
pub struct Link {
    pub connection: Arc<Connection>,
    pub account: Uuid,
    organization: Arc<Mutex<()>>,
}

impl Link {
    pub async fn open_organization(&self) -> OwnedMutexGuard<()> {
        Arc::clone(&self.organization).lock_owned().await
    }
}

fn held() -> &'static Mutex<Vec<Held>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static HELD: Mutex<Vec<Held>> = Mutex::const_new(Vec::new());
        &HELD
    }
    #[cfg(target_arch = "wasm32")]
    {
        thread_local! {
            static HELD: &'static Mutex<Vec<Held>> = Box::leak(Box::new(Mutex::const_new(Vec::new())));
        }
        HELD.with(|held| *held)
    }
}

/// A new connection signed in with `token`, and who it signed in as.
pub async fn connect(
    server_url: &str,
    token: &str,
) -> Result<(Arc<Connection>, Authenticated), ClientError> {
    open(server_url, token, &Clock::real()).await
}

/// How a session with `token` signs in: with none, by the Authorization header a proxy puts on
/// each request (`be TARGET ARGS` in a cloud environment).
pub fn credentials(token: &str) -> Credentials {
    match token.is_empty() {
        true => Credentials::Header,
        false => Credentials::Token(token.to_owned()),
    }
}

async fn open(
    server_url: &str,
    token: &str,
    clock: &Clock,
) -> Result<(Arc<Connection>, Authenticated), ClientError> {
    let socket = be_block_client::socket_url(server_url);
    let credentials = credentials(token);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let clock = clock.clone();
        home()
            .spawn(async move { Connection::connect(&socket, &clock, &credentials).await })
            .await
            .map_err(|error| ClientError::Disconnected(error.to_string()))?
    }
    #[cfg(target_arch = "wasm32")]
    {
        Connection::connect(&socket, clock, &credentials).await
    }
}

/// The connection held to `server_url` signed in with `token`, or a new one. Of several asking at
/// once one connects, and the others share what comes of it, the server out of reach too.
pub async fn signed_in(server_url: &str, token: &str, clock: &Clock) -> Result<Link, ClientError> {
    use std::sync::atomic::Ordering::Relaxed;
    let socket = be_block_client::socket_url(server_url);
    let before = ATTEMPTS.load(Relaxed);
    let mut held = held().lock().await;
    let ours = |held: &Held| held.socket == socket && held.token == token && held.clock.same(clock);
    match held.iter().find(|held| ours(held)).map(|held| &held.link) {
        Some(Ok(link)) if !link.connection.is_closed() => return Ok(link.clone()),
        Some(Err(Unreached { attempt, why })) if *attempt > before => {
            return Err(unreached(why).expect("only such are kept"));
        }
        _ => {}
    }
    let opened = open(server_url, token, clock).await;
    let opened = opened.map(|(connection, Authenticated { account, .. })| Link {
        connection,
        account,
        organization: Arc::new(Mutex::new(())),
    });
    let link = match &opened {
        Ok(link) => Some(Ok(link.clone())),
        Err(error) => unreached(error).map(|why| {
            let attempt = ATTEMPTS.fetch_add(1, Relaxed) + 1;
            Err(Unreached { attempt, why })
        }),
    };
    held.retain(|held| {
        let closed = |link: &Link| link.connection.is_closed();
        !ours(held) && !held.link.as_ref().is_ok_and(closed)
    });
    held.extend(link.map(|link| Held {
        socket: socket.clone(),
        token: token.to_owned(),
        clock: clock.clone(),
        link,
    }));
    opened
}

pub async fn adopt(server_url: &str, token: &str, account: Uuid, connection: Arc<Connection>) {
    let socket = be_block_client::socket_url(server_url);
    let mut held = held().lock().await;
    held.retain(|held| held.socket != socket || held.token != token);
    held.push(Held {
        socket,
        token: token.to_owned(),
        clock: Clock::real(),
        link: Ok(Link {
            connection,
            account,
            organization: Arc::new(Mutex::new(())),
        }),
    });
}

pub async fn forget(server_url: &str, token: &str) {
    let socket = be_block_client::socket_url(server_url);
    held()
        .lock()
        .await
        .retain(|held| held.socket != socket || held.token != token);
}

#[cfg(not(target_arch = "wasm32"))]
fn home() -> &'static tokio::runtime::Runtime {
    static HOME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("be-host-link")
            .on_thread_start(be_wasm_thread_priority::normal)
            .enable_all()
            .build()
            .unwrap_or_else(|error| panic!("failed to start the connection runtime: {error}"))
    })
}
