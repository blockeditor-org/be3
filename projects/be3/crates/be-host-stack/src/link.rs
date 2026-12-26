use std::sync::Arc;

use be_block_client::{ClientError, Clock, Connection, Credentials};
use be_block_protocol::Authenticated;
use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

struct Held {
    socket: String,
    token: String,
    clock: Clock,
    link: Link,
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

async fn open(
    server_url: &str,
    token: &str,
    clock: &Clock,
) -> Result<(Arc<Connection>, Authenticated), ClientError> {
    let socket = be_block_client::socket_url(server_url);
    let credentials = Credentials::Token(token.to_owned());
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

pub async fn signed_in(server_url: &str, token: &str, clock: &Clock) -> Result<Link, ClientError> {
    let socket = be_block_client::socket_url(server_url);
    let mut held = held().lock().await;
    held.retain(|held| !held.link.connection.is_closed());
    if let Some(held) = held
        .iter()
        .find(|held| held.socket == socket && held.token == token && held.clock.same(clock))
    {
        return Ok(held.link.clone());
    }
    let (connection, Authenticated { account, .. }) = open(server_url, token, clock).await?;
    let link = Link {
        connection,
        account,
        organization: Arc::new(Mutex::new(())),
    };
    held.push(Held {
        socket,
        token: token.to_owned(),
        clock: clock.clone(),
        link: link.clone(),
    });
    Ok(link)
}

pub async fn adopt(server_url: &str, token: &str, account: Uuid, connection: Arc<Connection>) {
    let socket = be_block_client::socket_url(server_url);
    let mut held = held().lock().await;
    held.retain(|held| held.socket != socket || held.token != token);
    held.push(Held {
        socket,
        token: token.to_owned(),
        clock: Clock::real(),
        link: Link {
            connection,
            account,
            organization: Arc::new(Mutex::new(())),
        },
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
