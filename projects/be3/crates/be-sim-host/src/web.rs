//! The hosts a test's network reaches besides its server's (`Seams::web`).

use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

/// What a host answers a request with.
pub enum Answer {
    Body(Vec<u8>),
    /// A redirect to this URL.
    Redirect(String),
    /// It wants a token it was not given, as a server's gateway does.
    Unauthorized,
    NotFound,
}

type Serve = Arc<dyn Fn(&str) -> Answer + Send + Sync>;

/// Answers for the hosts a test serves; none is reached until it does (`serve`). Clones are of
/// one.
#[derive(Clone, Default)]
pub struct Web(Arc<Mutex<Option<Serve>>>);

impl Web {
    /// Answers each GET for `https://HOST/PATH` with `serve` of `HOST/PATH`.
    pub fn serve(&self, serve: impl Fn(&str) -> Answer + Send + Sync + 'static) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(serve));
    }

    /// A connection to `host`, served on `runtime`.
    pub(crate) fn connect(
        &self,
        host: &str,
        runtime: &tokio::runtime::Handle,
    ) -> Option<DuplexStream> {
        let serve = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let (near, mut far) = tokio::io::duplex(64 * 1024);
        let host = host.to_owned();
        runtime.spawn(async move {
            let mut asked = Vec::new();
            while !asked.ends_with(b"\r\n\r\n") {
                match far.read_u8().await {
                    Ok(byte) => asked.push(byte),
                    Err(_) => return,
                }
            }
            let asked = String::from_utf8_lossy(&asked);
            let path = asked.split(' ').nth(1).unwrap_or_default();
            let (status, header, body) = match serve(&format!("{host}{path}")) {
                Answer::Body(body) => ("200 OK", String::new(), body),
                Answer::Redirect(to) => ("302 Found", format!("Location: {to}\r\n"), Vec::new()),
                Answer::Unauthorized => ("401 Unauthorized", String::new(), Vec::new()),
                Answer::NotFound => ("404 Not Found", String::new(), Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\n{header}Content-Length: {}\r\n\r\n",
                body.len()
            );
            let _ = far.write_all(head.as_bytes()).await;
            let _ = far.write_all(&body).await;
        });
        Some(near)
    }
}
