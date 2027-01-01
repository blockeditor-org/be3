//! The tools' blocking client for a Bunny storage zone and the CDN in front of it, which
//! be-tool-local's `deploy` and be-tool-build-helper upload with. Bunny's storage API takes the
//! zone's password as an `AccessKey` header on every call and checks a `Checksum` header (the
//! uppercase SHA-256 of the body) on a `PUT`. Its CDN answers `HEAD` without one.
//!
//! Whether the storage API answers a keyed `HEAD` is not established: Bunny documents only
//! `GET`, `PUT`, `DELETE` and listing, and nothing here has been tried against the real zone.
//! [`Storage::put_content_addressed`] asks it with one all the same, and when it is refused (any
//! 4xx but 404, or 501) falls back to reading the stored bytes back and hashing them.
//!
//! Calls through `https://` go through the environment's proxy; plain `http://`, which only tests
//! use, does not. A call that fails to connect, or that the server answers 429 or 5xx, is tried
//! up to three times more.

use std::{fs::File, io::Read, path::Path, sync::Arc, time::Duration};

use be_lib_sha256::sha256_read;

/// What a `PUT` sends.
#[derive(Clone, Copy)]
pub enum Body<'a> {
    Bytes(&'a [u8]),
    /// A file, streamed from disk rather than read into memory.
    File(&'a Path),
}

/// What [`Storage::put_if_absent`] or [`Storage::put_content_addressed`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Put {
    /// Nothing was there, and now the body is.
    Stored,
    /// The same bytes were already there, so nothing was sent.
    Present,
}

pub struct Storage {
    key: Option<String>,
    proxied: ureq::Agent,
    direct: ureq::Agent,
}

const RETRIES: u32 = 3;

/// The web's own roots, and those this machine trusts, or that `SSL_CERT_FILE` names in their
/// place, as an agent's machine does for the proxy that signs in to the zone for it.
fn trust() -> Result<rustls::ClientConfig, rustls::Error> {
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

// ureq's requests answer with ureq's own `Error`, which `call` retries on and passes on as it
// comes, so its size is ureq's.
#[allow(clippy::result_large_err)]
impl Storage {
    /// A client that sends `key`, the storage zone's password, with every `get`, `put` and `delete`. Without
    /// one, only [`Storage::head`] and [`Storage::agent`] can be of use.
    pub fn new(key: Option<String>) -> Self {
        let builder = || {
            ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(30))
                .timeout_read(Duration::from_secs(600))
                .timeout_write(Duration::from_secs(600))
        };
        Self {
            key,
            proxied: match trust() {
                Ok(trust) => builder().tls_config(Arc::new(trust)),
                Err(_) => builder(),
            }
            .try_proxy_from_env(true)
            .build(),
            direct: builder().build(),
        }
    }

    /// Whether it was given a key, without which `get`, `put` and `delete` fail before sending anything.
    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    /// The agent for other calls to `url`, such as reading a file back through the CDN.
    pub fn agent(&self, url: &str) -> &ureq::Agent {
        match url.starts_with("https://") {
            true => &self.proxied,
            false => &self.direct,
        }
    }

    /// Whether `url` answers a `HEAD`, which is sent without the key, as the CDN takes it.
    pub fn head(&self, url: &str) -> Result<bool, String> {
        match self.call(url, || self.agent(url).head(url).call()) {
            Ok(_) => Ok(true),
            Err(ureq::Error::Status(404, _)) => Ok(false),
            Err(error) => Err(format!("asking for {url} failed: {error}")),
        }
    }

    /// What the storage zone holds at `url`, or `None` when it holds nothing there.
    pub fn get(&self, url: &str) -> Result<Option<Box<dyn Read + Send + Sync>>, String> {
        let key = self.key()?;
        match self.call(url, || {
            self.agent(url).get(url).set("AccessKey", key).call()
        }) {
            Ok(response) => Ok(Some(response.into_reader())),
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(error) => Err(format!("reading {url} failed: {error}")),
        }
    }

    /// Uploads `body`, whose SHA-256 is `sha256`, to `url`, replacing whatever was there.
    pub fn put(
        &self,
        url: &str,
        body: Body<'_>,
        sha256: &str,
        content_type: &str,
    ) -> Result<(), String> {
        let key = self.key()?;
        let checksum = sha256.to_ascii_uppercase();
        if let Body::File(path) = body {
            File::open(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        }
        self.call(url, || {
            let request = self
                .agent(url)
                .put(url)
                .set("AccessKey", key)
                .set("Checksum", &checksum)
                .set("Content-Type", content_type);
            match body {
                Body::Bytes(bytes) => request.send_bytes(bytes),
                // With its Content-Length, so the file goes as it is rather than chunked.
                Body::File(path) => {
                    let file = File::open(path)?;
                    let size = file.metadata()?.len();
                    request.set("Content-Length", &size.to_string()).send(file)
                }
            }
        })
        .map_err(|error| format!("uploading to {url} failed: {error}"))?;
        Ok(())
    }

    /// Deletes what the storage zone holds at `url`, if it holds anything there.
    pub fn delete(&self, url: &str) -> Result<(), String> {
        let key = self.key()?;
        match self.call(url, || {
            self.agent(url).delete(url).set("AccessKey", key).call()
        }) {
            Ok(_) | Err(ureq::Error::Status(404, _)) => Ok(()),
            Err(error) => Err(format!("deleting {url} failed: {error}")),
        }
    }

    /// Uploads `body` to `url` unless the zone already holds it there, for a path that names one
    /// set of bytes and never changes: it refuses to replace different bytes.
    pub fn put_if_absent(
        &self,
        url: &str,
        body: Body<'_>,
        sha256: &str,
        content_type: &str,
    ) -> Result<Put, String> {
        let Some(stored) = self.get(url)? else {
            self.put(url, body, sha256, content_type)?;
            return Ok(Put::Stored);
        };
        let (existing, _) =
            sha256_read(stored).map_err(|error| format!("reading {url} failed: {error}"))?;
        if existing != sha256 {
            return Err(format!(
                "refusing to overwrite {url}, which holds other bytes (SHA-256 {existing}, not {sha256})"
            ));
        }
        Ok(Put::Present)
    }

    /// Uploads `body` to `url` unless the zone already holds a file there, for a path named by
    /// its content's SHA-256 (`files/{sha256}`), where a file being there means it holds these
    /// bytes. It asks with a keyed `HEAD` on the storage API rather than downloading the file;
    /// when the zone refuses that, it does what [`Storage::put_if_absent`] does.
    pub fn put_content_addressed(
        &self,
        url: &str,
        body: Body<'_>,
        sha256: &str,
        content_type: &str,
    ) -> Result<Put, String> {
        let key = self.key()?;
        match self.call(url, || {
            self.agent(url).head(url).set("AccessKey", key).call()
        }) {
            Ok(_) => Ok(Put::Present),
            Err(ureq::Error::Status(404, _)) => {
                self.put(url, body, sha256, content_type)?;
                Ok(Put::Stored)
            }
            // Refused, as 400, 405 or 501 would say. Any other 4xx falls back too: what the zone
            // answers a `HEAD` it does not take is unknown, and a wrong key fails the `GET` as well.
            Err(ureq::Error::Status(400..=499 | 501, _)) => {
                self.put_if_absent(url, body, sha256, content_type)
            }
            Err(error) => Err(format!("asking for {url} failed: {error}")),
        }
    }

    fn key(&self) -> Result<&str, String> {
        self.key
            .as_deref()
            .ok_or_else(|| "no storage key was given".to_owned())
    }

    fn call(
        &self,
        url: &str,
        mut send: impl FnMut() -> Result<ureq::Response, ureq::Error>,
    ) -> Result<ureq::Response, ureq::Error> {
        let mut wait = Duration::from_secs(1);
        let mut tries = 0;
        loop {
            let result = send();
            let transient = match &result {
                Err(ureq::Error::Transport(_)) => true,
                Err(ureq::Error::Status(status, _)) => *status == 429 || *status >= 500,
                Ok(_) => false,
            };
            if !transient || tries == RETRIES {
                return result;
            }
            tries += 1;
            eprintln!("{url}: trying again in {}s", wait.as_secs());
            std::thread::sleep(wait);
            wait *= 2;
        }
    }
}

#[cfg(test)]
mod tests;
